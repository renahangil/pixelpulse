// SPDX-License-Identifier: GPL-3.0-only
#include "pp_main_model.hpp"
#include <cassert>
#include <iostream>
using namespace pixelpulse;

int main() {
  TelemetryView view{};
  view.state = TelemetryState::live;
  view.metrics[0] = {true, 0};
  view.metrics[1] = {true, 1000};
  view.metrics[2] = {false, 333};
  view.metrics[3] = {true, 500};
  auto model = make_main_model(PresentationStatus::live, view);
  assert(model.metrics[0].available && model.metrics[0].segments == 0);
  assert(model.metrics[1].available && model.metrics[1].segments == 16);
  assert(!model.metrics[2].available && model.metrics[2].value == 0);
  assert(model.metrics[3].segments == 8);
  assert(same_main_model(model, make_main_model(PresentationStatus::live, view)));
  view.metrics[0].value = 1001;
  auto invalid = make_main_model(PresentationStatus::live, view);
  assert(!invalid.metrics[0].available && !same_main_model(model, invalid));
  view.state = TelemetryState::paused;
  auto paused = make_main_model(PresentationStatus::paused, view);
  assert(paused.metrics[1].available && paused.metrics[1].value == 1000);
  assert(!same_main_model(model, paused));
  for (auto state : {PresentationStatus::idle, PresentationStatus::waiting,
                     PresentationStatus::unavailable, PresentationStatus::stale}) {
    const auto unavailable = make_main_model(state, view);
    for (const auto& metric : unavailable.metrics) assert(!metric.available);
    assert(status_label(state)[0] != '\0');
  }
  assert(!make_main_model(PresentationStatus::live, view).metrics[1].available);
  std::cout << "MAIN model tests passed\n";
}
