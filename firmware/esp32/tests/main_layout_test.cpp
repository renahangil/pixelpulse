// SPDX-License-Identifier: GPL-3.0-only
#include "pp_main_model.hpp"
#include <cassert>
#include <iostream>
using namespace pixelpulse;
bool overlaps(MainRect a, MainRect b) { return a.x < b.x+b.w && b.x < a.x+a.w && a.y < b.y+b.h && b.y < a.y+a.h; }
int main() {
  for(unsigned n=0;n<=2;++n) {
    for(unsigned i=0;i<4;++i) {
      auto h=hardware_rect(i,n); assert(inside_panel(h)); assert(h.y+h.h<=405);
      assert((h.w-24)/16-3>=9);
      for(unsigned j=0;j<i;++j) assert(!overlaps(h,hardware_rect(j,n)));
      for(unsigned j=0;j<n;++j) assert(!overlaps(h,provider_rect(j,n)));
    }
    for(unsigned j=0;j<n;++j) { auto r=provider_rect(j,n); assert(inside_panel(r));assert(r.y+r.h<=405);assert((r.w-24)/16-3>=9); }
    if(n==2)assert(!overlaps(provider_rect(0,n),provider_rect(1,n)));
  }
  TelemetryView view{}; view.state=TelemetryState::live; view.metrics[0]={true,0};
  MainAiPresentation a{}; a.providers[0].enabled=true; a.providers[0].windows[0]={300,AiReadingState::current,1000};
  assert(ai_count(make_main_model(PresentationStatus::live,view,a).ai)==0);
  a.share=true; auto m=make_main_model(PresentationStatus::live,view,a); assert(ai_count(m.ai)==1);assert(m.metrics[0].available);assert(ai_segments(m.ai.providers[0].windows[0])==16);
  assert(ai_count(make_main_model(PresentationStatus::stale,view,a).ai)==0);
  a.providers[1].enabled=true; a.providers[1].windows[0]={10080,AiReadingState::stale,900}; a.providers[1].windows[1]={300,AiReadingState::current,0};
  auto both=make_main_model(PresentationStatus::live,view,a);assert(ai_count(both.ai)==2);assert(!same_main_model(m,both));
  assert(both.ai.providers[1].windows[0].minutes==300);assert(both.ai.providers[1].windows[0].state==AiReadingState::current);
  assert(both.ai.providers[1].windows[1].used_x10==0);assert(ai_segments(both.ai.providers[1].windows[1])==0);
  a.providers[0].windows[0].used_x10=1001;assert(visible_ai(a).providers[0].windows[0].state==AiReadingState::unavailable);
  a.providers[0].windows[0]={300,AiReadingState::current,500};a.providers[0].windows[1]=a.providers[0].windows[0];assert(visible_ai(a).providers[0].windows[1].minutes==0);assert(visible_ai(a).providers[0].windows[0].state==AiReadingState::unavailable);
  assert(ai_segments(a.providers[0].windows[0])==8);
  std::cout << "Adaptive MAIN bounds, consent, ordering, state and segment checks passed\n";
}
