// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include "pp_verification.hpp"
#include <limits>

namespace pixelpulse {
constexpr std::uint32_t telemetry_ttl_ms = 10000;
constexpr std::uint32_t negotiation_ms = 3000;
enum class TelemetryState : std::uint8_t { unavailable, live, paused };
// Local presentation reason only; never changes PP1 wire data.
enum class PresentationStatus : std::uint8_t { idle, waiting, unavailable, live, paused, stale };
struct Metric {
  bool available = false;
  std::uint16_t value = 0; // tenths of a percentage point
};
struct TelemetryView {
  TelemetryState state = TelemetryState::unavailable;
  bool age_available = false;
  std::uint32_t age_ms = 0;
  Metric metrics[4]{};
};

// One fixed input buffer, one snapshot and no allocation/side effects.
class TelemetryResponder {
 public:
  TelemetryResponder(const char* id, const char* firmware,
                     bool touch = false, bool brightness = false)
    : identity_(id, firmware, touch, brightness) {}

  void tick(std::uint32_t now) {
    if ((phase_ == Phase::challenged && elapsed(now, changed_) >= negotiation_ms) ||
        (phase_ == Phase::ready && elapsed(now, changed_) >= telemetry_ttl_ms)) {
      const bool expired = phase_ == Phase::ready;
      clear();
      stale_ = expired;
    }
    // Invalidate live presentation permanently once the actual measurement
    // reaches its TTL; a fresh accepted sample may restore it.
    if (view_.state == TelemetryState::live &&
        elapsed(now, changed_) >= telemetry_ttl_ms - view_.age_ms) {
      view_ = {};
      stale_ = true;
    }
  }

  // Used only when the bounded adapter abandons an incomplete reply.
  void abort() { clear(); size_ = 0; discard_ = false; }

  TelemetryView presentation(std::uint32_t now) {
    tick(now);
    TelemetryView result = view_;
    if (result.age_available) {
      const std::uint32_t delta = elapsed(now, changed_);
      const auto max = (std::numeric_limits<std::uint32_t>::max)();
      result.age_ms = delta > max - result.age_ms ? max : result.age_ms + delta;
    }
    return result;
  }

  PresentationStatus status(std::uint32_t now) {
    tick(now);
    if (stale_) return PresentationStatus::stale;
    if (phase_ == Phase::idle) return PresentationStatus::idle;
    if (phase_ == Phase::challenged || last_seq_ == 0) return PresentationStatus::waiting;
    if (view_.state == TelemetryState::live) return PresentationStatus::live;
    if (view_.state == TelemetryState::paused) return PresentationStatus::paused;
    return PresentationStatus::unavailable;
  }

  bool feed(std::uint8_t byte, std::uint32_t now, Reply& reply) {
    tick(now);
    reply.size = 0;
    if (byte != '\n') {
      if (!discard_) {
        if (size_ == max_frame) {
          if (prefixed()) clear();
          discard_ = true;
        } else {
          line_[size_++] = static_cast<char>(byte);
        }
      }
      return false;
    }
    const bool usable = !discard_ && prefixed();
    std::size_t len = size_;
    size_ = 0;
    discard_ = false;
    if (!usable) return false; // non-protocol logs ignored
    if (len && line_[len - 1] == '\r') --len;
    char nonce[33]{};
    if (identity_.respond(line_, len, reply, nonce)) {
      clear();
      std::memcpy(session_, nonce, sizeof session_);
      phase_ = Phase::challenged;
      changed_ = now;
      return true;
    }
    if (phase_ == Phase::idle) return false;
    Cursor c{line_ + 4, line_ + len};
    if (c.literal("{\"type\":\"telemetry_open\"")) {
      if (phase_ != Phase::challenged || !header(c) || !c.literal("}") || !c.done()) {
        clear(); return false;
      }
      const int n = std::snprintf(reply.bytes, sizeof reply.bytes,
        "PP1 {\"type\":\"telemetry_ready\",\"version\":1,\"telemetry_version\":1,\"session\":\"%s\"}\n", session_);
      if (n <= 0 || static_cast<std::size_t>(n) > max_frame + 1) {
        clear(); return false;
      }
      reply.size = static_cast<std::size_t>(n);
      phase_ = Phase::ready;
      changed_ = now;
      return true;
    }
    if (c.literal("{\"type\":\"telemetry_stop\"")) {
      // A valid stop ends the session; a malformed or foreign PP1 stop also
      // fails closed. Neither path acknowledges or changes any hardware.
      clear();
      return false;
    }
    TelemetryView next{};
    std::uint32_t seq = 0;
    if (phase_ != Phase::ready ||
        !c.literal("{\"type\":\"telemetry_sample\"") || !header(c) ||
        !sample(c, next, seq) || seq <= last_seq_) {
      clear();
      return false;
    }
    last_seq_ = seq;
    changed_ = now;
    view_ = next;
    stale_ = false;
    return false; // no sample acknowledgement, no unsolicited output
  }

 private:
  enum class Phase : std::uint8_t { idle, challenged, ready };
  struct Cursor {
    const char* p;
    const char* end;
    bool done() const { return p == end; }
    bool literal(const char* s) {
      const std::size_t n = std::strlen(s);
      if (static_cast<std::size_t>(end - p) < n || std::memcmp(p, s, n)) return false;
      p += n;
      return true;
    }
    bool number(std::uint32_t& out) {
      if (p == end || *p < '0' || *p > '9') return false;
      const bool zero = *p == '0';
      out = 0;
      do {
        const auto digit = static_cast<std::uint32_t>(*p++ - '0');
        const auto max = (std::numeric_limits<std::uint32_t>::max)();
        if (out > (max - digit) / 10) return false;
        out = out * 10 + digit;
        if (zero && p != end && *p >= '0' && *p <= '9') return false;
      } while (p != end && *p >= '0' && *p <= '9');
      return true;
    }
    bool nullable(bool& available, std::uint32_t& out) {
      if (literal("null")) { available = false; out = 0; return true; }
      available = true;
      return number(out);
    }
  };

  static std::uint32_t elapsed(std::uint32_t now, std::uint32_t then) { return now - then; }
  bool prefixed() const { return size_ >= 4 && std::memcmp(line_, "PP1 ", 4) == 0; }
  void clear() {
    phase_ = Phase::idle;
    stale_ = false;
    session_[0] = '\0';
    last_seq_ = 0;
    changed_ = 0;
    view_ = {};
  }
  bool header(Cursor& c) const {
    return c.literal(",\"version\":1,\"telemetry_version\":1,\"session\":\"") &&
           c.literal(session_) && c.literal("\"");
  }
  static bool sample(Cursor& c, TelemetryView& v, std::uint32_t& seq) {
    if (!c.literal(",\"seq\":") || !c.number(seq) || seq == 0 ||
        !c.literal(",\"state\":\"")) return false;
    if (c.literal("live\"")) v.state = TelemetryState::live;
    else if (c.literal("paused\"")) v.state = TelemetryState::paused;
    else if (c.literal("unavailable\"")) v.state = TelemetryState::unavailable;
    else return false;
    if (!c.literal(",\"sample_age_ms\":") || !c.nullable(v.age_available, v.age_ms)) return false;
    constexpr const char* fields[] = {
      ",\"cpu_pct_x10\":", ",\"ram_pct_x10\":", ",\"gpu_pct_x10\":", ",\"disk_pct_x10\":"
    };
    bool any = false;
    for (std::size_t i = 0; i < 4; ++i) {
      std::uint32_t value = 0;
      if (!c.literal(fields[i]) || !c.nullable(v.metrics[i].available, value) || value > 1000) return false;
      v.metrics[i].value = static_cast<std::uint16_t>(value);
      any = any || v.metrics[i].available;
    }
    if (!c.literal("}") || !c.done()) return false;
    if (v.state == TelemetryState::live) return any && v.age_available && v.age_ms < telemetry_ttl_ms;
    if (v.state == TelemetryState::paused) return any == v.age_available;
    return !any && !v.age_available;
  }

  VerificationIdentity identity_;
  char line_[max_frame]{};
  char session_[33]{};
  std::size_t size_ = 0;
  bool discard_ = false, stale_ = false;
  Phase phase_ = Phase::idle;
  std::uint32_t changed_ = 0, last_seq_ = 0;
  TelemetryView view_{};
};
} // namespace pixelpulse
