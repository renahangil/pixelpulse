// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include "pp_telemetry.hpp"

namespace pixelpulse {
// Bounded Arduino-style UART poll, with one reply and no task or heap.
class TelemetrySerialAdapter {
 public:
  TelemetrySerialAdapter(const char* id, const char* firmware,
                         bool touch = false, bool brightness = false)
    : receiver_(id, firmware, touch, brightness) {}

  template <typename UART> void poll(UART& uart, std::uint32_t now) {
    constexpr std::size_t budget = 256;
    receiver_.tick(now);
    if (offset_ < pending_.size && now - pending_at_ >= negotiation_ms) {
      receiver_.abort();
      offset_ = pending_.size = 0;
      return;
    }
    if (offset_ == pending_.size) {
      offset_ = pending_.size = 0;
      for (std::size_t i = 0; i < budget && uart.available() > 0; ++i) {
        const int byte = uart.read();
        if (byte < 0) break;
        if (receiver_.feed(static_cast<std::uint8_t>(byte), now, pending_)) {
          pending_at_ = now;
          break;
        }
      }
    }
    if (offset_ < pending_.size) {
      const int available = uart.availableForWrite();
      if (available <= 0) return;
      std::size_t count = pending_.size - offset_;
      if (count > budget) count = budget;
      if (count > static_cast<std::size_t>(available)) count = static_cast<std::size_t>(available);
      const std::size_t written = uart.write(
        reinterpret_cast<const std::uint8_t*>(pending_.bytes + offset_), count);
      offset_ += written <= count ? written : count;
    }
  }
  TelemetryView presentation(std::uint32_t now) { return receiver_.presentation(now); }
  PresentationStatus status(std::uint32_t now) { return receiver_.status(now); }

 private:
  TelemetryResponder receiver_;
  Reply pending_{};
  std::size_t offset_ = 0;
  std::uint32_t pending_at_ = 0;
};
} // namespace pixelpulse
