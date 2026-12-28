// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>

namespace pixelpulse {
constexpr std::size_t max_frame = 512;
struct Reply { char bytes[max_frame + 2]{}; std::size_t size = 0; };

// Only the v1 verification grammar is accepted. No heap, general JSON
// dependency, GPIO access, reset, logging or unsolicited output.
class VerificationIdentity {
 public:
  VerificationIdentity(const char* device_id, const char* firmware,
                        bool touch = false, bool brightness = false)
    : touch_(touch), brightness_(brightness) {
    valid_ = copy_token(device_id, id_, sizeof id_) &&
             copy_token(firmware, firmware_, sizeof firmware_);
  }

  bool respond(const char* line, std::size_t len, Reply& reply, char* nonce) {
    reply.size = 0;
    if (!valid_ || !decode(line, len, nonce)) return false;
    const int n = std::snprintf(reply.bytes, sizeof reply.bytes,
      "PP1 {\"type\":\"hello_ack\",\"version\":1,\"nonce\":\"%s\","
      "\"board\":\"esp32-4848s040c-ciy1\",\"device_id\":\"%s\","
      "\"firmware\":\"%s\",\"capabilities\":{\"width\":480,\"height\":480,"
      "\"touch\":%s,\"brightness\":%s}}\n", nonce, id_, firmware_,
      touch_ ? "true" : "false", brightness_ ? "true" : "false");
    if (n <= 0 || static_cast<std::size_t>(n) > max_frame + 1) return false;
    reply.size = static_cast<std::size_t>(n);
    return true;
  }

 private:
  static bool token(char c) {
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
           (c >= '0' && c <= '9') || c == '.' || c == '_' || c == '-';
  }
  static bool copy_token(const char* src, char* dst, std::size_t cap) {
    if (!src || !*src) return false;
    for (std::size_t i = 0; i < cap; ++i) {
      if (src[i] == '\0') { dst[i] = '\0'; return true; }
      if (i + 1 == cap || !token(src[i])) return false;
      dst[i] = src[i];
    }
    return false;
  }
  struct Cursor {
    const char* p; const char* end;
    void ws() { while (p != end && (*p == ' ' || *p == '\t' || *p == '\r')) ++p; }
    bool take(char ch) { ws(); if (p == end || *p != ch) return false; ++p; return true; }
    bool literal(const char* s) {
      ws();
      const std::size_t n = std::strlen(s);
      if (static_cast<std::size_t>(end - p) < n || std::memcmp(p, s, n)) return false;
      p += n; return true;
    }
    bool nonce(char* out) {
      if (!take('"')) return false;
      for (std::size_t i = 0; i < 32; ++i) {
        if (p == end || !((*p >= '0' && *p <= '9') || (*p >= 'a' && *p <= 'f'))) return false;
        out[i] = *p++;
      }
      // No whitespace inside a JSON string.
      if (p == end || *p++ != '"') return false;
      out[32] = '\0'; return true;
    }
  };
  static bool decode(const char* line, std::size_t n, char* nonce) {
    if (n < 4 || std::memcmp(line, "PP1 ", 4)) return false;
    Cursor c{line + 4, line + n};
    if (!c.take('{')) return false;
    unsigned seen = 0;
    for (unsigned i = 0; i < 3; ++i) {
      unsigned field = 0;
      if (c.literal("\"type\"")) {
        field = 1; if (!c.take(':') || !c.literal("\"hello\"")) return false;
      } else if (c.literal("\"version\"")) {
        field = 2; if (!c.take(':') || !c.literal("1")) return false;
      } else if (c.literal("\"nonce\"")) {
        field = 4; if (!c.take(':') || !c.nonce(nonce)) return false;
      } else return false;
      if (seen & field) return false;
      seen |= field;
      if (i < 2 && !c.take(',')) return false;
    }
    if (seen != 7 || !c.take('}')) return false;
    c.ws();
    return c.p == c.end;
  }

  char id_[65]{};
  char firmware_[33]{};
  bool valid_ = false, touch_, brightness_;
};

// Verification-only wrapper retains the original bounded streaming grammar.
class VerificationResponder {
 public:
  VerificationResponder(const char* id, const char* firmware,
                        bool touch = false, bool brightness = false)
    : identity_(id, firmware, touch, brightness) {}
  bool feed(std::uint8_t byte, Reply& reply) {
    reply.size = 0;
    if (byte != '\n') {
      if (!discard_) {
        if (size_ == max_frame) discard_ = true;
        else line_[size_++] = static_cast<char>(byte);
      }
      return false;
    }
    const bool usable = !discard_;
    std::size_t len = size_;
    size_ = 0;
    discard_ = false;
    if (!usable) return false;
    if (len && line_[len - 1] == '\r') --len;
    char nonce[33]{};
    return identity_.respond(line_, len, reply, nonce);
  }
 private:
  VerificationIdentity identity_;
  char line_[max_frame]{};
  std::size_t size_ = 0;
  bool discard_ = false;
};
} // namespace pixelpulse
