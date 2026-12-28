// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include "pp_verification.hpp"

namespace pixelpulse {
// UART must expose available/read/availableForWrite/write (Arduino-like).
// Stop reading while a reply is pending; do not spin or flush. The caller
// schedules poll in its existing device loop, without a dedicated task.
class SerialAdapter {
 public:
  SerialAdapter(const char* id, const char* firmware,
                bool touch = false, bool brightness = false)
    : responder_(id, firmware, touch, brightness) {}

  template <typename UART> void poll(UART& uart) {
    constexpr std::size_t budget = 256;
    if (offset_ == pending_.size) {
      offset_ = pending_.size = 0;
      for (std::size_t i = 0; i < budget && uart.available() > 0; ++i) {
        const int byte = uart.read();
        if (byte < 0) break;
        if (responder_.feed(static_cast<std::uint8_t>(byte), pending_)) break;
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
      // A short write is retried on the next poll, not within this poll.
      offset_ += written <= count ? written : count;
    }
  }
 private:
  VerificationResponder responder_;
  Reply pending_{};
  std::size_t offset_ = 0;
};
} // namespace pixelpulse
