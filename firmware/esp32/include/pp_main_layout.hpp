// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include <cstdint>
#include <cstddef>

namespace pixelpulse {
enum class AiReadingState : std::uint8_t { unavailable, current, stale };
struct AiWindow {
  std::uint32_t minutes = 0; // zero means no known/applicable window
  AiReadingState state = AiReadingState::unavailable;
  std::uint16_t used_x10 = 0;
};
struct AiProvider {
  bool enabled = false;
  AiWindow windows[2]{};
};
struct MainAiPresentation {
  bool share = false;
  AiProvider providers[2]{}; // ChatGPT, Claude
  // Explicit value initialization keeps the default reference argument portable across GCC/MSVC.
  constexpr MainAiPresentation() noexcept : share(false), providers{} {}
};
// The caller supplies a trusted, normalized snapshot. Never interpret absence as zero.
inline MainAiPresentation visible_ai(const MainAiPresentation& input) {
  MainAiPresentation result{};
  if (!input.share) return result;
  result.share = true;
  for (unsigned i=0; i<2; ++i) {
    if (!input.providers[i].enabled) continue;
    auto& dest = result.providers[i];
    dest.enabled = true;
    unsigned index = 0;
    for (const auto& window : input.providers[i].windows) {
      if (!window.minutes) continue;
      if (index && dest.windows[0].minutes == window.minutes) {
        // Ambiguous duplicate duration: never pick a measurement arbitrarily.
        dest.windows[0] = {window.minutes, AiReadingState::unavailable, 0};
        continue;
      }
      auto value = window;
      if (value.state != AiReadingState::current || value.used_x10 > 1000) {
        if (value.state != AiReadingState::stale) value.state = AiReadingState::unavailable;
        value.used_x10 = 0;
      }
      dest.windows[index++] = value;
    }
    if (index == 2 && dest.windows[0].minutes > dest.windows[1].minutes) {
      const auto first = dest.windows[0]; dest.windows[0] = dest.windows[1]; dest.windows[1] = first;
    }
  }
  return result;
}
inline bool same_ai(const MainAiPresentation& a, const MainAiPresentation& b) {
  if (a.share != b.share) return false;
  for (unsigned i=0; i<2; ++i) {
    if (a.providers[i].enabled != b.providers[i].enabled) return false;
    for (unsigned j=0; j<2; ++j) {
      const auto& x = a.providers[i].windows[j]; const auto& y = b.providers[i].windows[j];
      if (x.minutes != y.minutes || x.state != y.state || x.used_x10 != y.used_x10) return false;
    }
  }
  return true;
}
struct MainRect { int x,y,w,h; };
inline unsigned ai_count(const MainAiPresentation& a) {
  return a.share ? unsigned(a.providers[0].enabled) + unsigned(a.providers[1].enabled) : 0;
}
inline MainRect hardware_rect(unsigned i, unsigned count) {
  return count ? MainRect{18 + int(i%2)*225, 78 + int(i/2)*72, 219, 66}
               : MainRect{18, 75 + int(i)*81, 444, 75};
}
inline MainRect provider_rect(unsigned rank, unsigned count) {
  return count == 1 ? MainRect{18, 255, 444, 135}
                    : MainRect{18 + int(rank)*225, 255, 219, 135};
}
inline bool inside_panel(const MainRect& r) {
  return r.x >= 0 && r.y >= 0 && r.w > 0 && r.h > 0 && r.x+r.w <= 480 && r.y+r.h <= 480;
}
inline unsigned ai_segments(const AiWindow& w) {
  return w.state == AiReadingState::current && w.used_x10 <= 1000
      ? (w.used_x10 * 16u + 500u) / 1000u : 0;
}
} // namespace pixelpulse

