// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include "pp_telemetry.hpp"
#include "pp_main_layout.hpp"

namespace pixelpulse {
struct MainMetric {
  bool available = false;
  std::uint16_t value = 0;
  unsigned segments = 0;
};
struct MainModel {
  PresentationStatus status = PresentationStatus::idle;
  MainMetric metrics[4]{};
  bool gpu_integrated = false;
  char disk_letter = 0;
  std::uint32_t sequence = 0;
  MainAiPresentation ai{};
};

inline MainModel make_main_model(PresentationStatus status, const TelemetryView& view,
                                 const MainAiPresentation& ai = {}) {
  MainModel model{};
  model.status = status;
  // Do not display shared AI data without an active telemetry session.
  if (status == PresentationStatus::live || status == PresentationStatus::paused)
    model.ai = visible_ai(ai);
  // Only fresh/explicitly paused snapshots may be shown. Never substitute zero.
  if ((status == PresentationStatus::live && view.state != TelemetryState::live) ||
      (status == PresentationStatus::paused && view.state != TelemetryState::paused) ||
      (status != PresentationStatus::live && status != PresentationStatus::paused)) return model;
  model.gpu_integrated = view.gpu_integrated;
  model.disk_letter = view.disk_letter;
  model.sequence = view.sequence;
  for (std::size_t i = 0; i < 4; ++i) {
    const auto& m = view.metrics[i];
    if (!m.available || m.value > 1000) continue;
    model.metrics[i] = {true, m.value, static_cast<unsigned>((m.value * 16u + 500u) / 1000u)};
  }
  return model;
}
inline bool same_main_model(const MainModel& a, const MainModel& b) {
  if (a.status != b.status || a.gpu_integrated != b.gpu_integrated ||
      a.disk_letter != b.disk_letter) return false;
  for (std::size_t i=0; i<4; ++i)
    if (a.metrics[i].available != b.metrics[i].available ||
        a.metrics[i].value != b.metrics[i].value) return false;
  return same_ai(a.ai, b.ai);
}
inline const char* status_label(PresentationStatus status) {
  switch (status) {
    case PresentationStatus::live: return "CONNECTED";
    case PresentationStatus::paused: return "PAUSED";
    case PresentationStatus::stale: return "DATA EXPIRED";
    case PresentationStatus::waiting: return "WAITING FOR DATA";
    case PresentationStatus::unavailable: return "DATA UNAVAILABLE";
    default: return "NO ACTIVE SESSION";
  }
}
} // namespace pixelpulse

