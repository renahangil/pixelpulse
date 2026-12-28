// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#ifdef PIXELPULSE_CIY1_MAIN
#include <Arduino.h>
#include <esp32_smartdisplay.h>
#include <esp_heap_caps.h>
#include "pp_main_model.hpp"

namespace pixelpulse {
// Single owner on the Arduino loop; fixed objects, no per-frame allocation.
class MainDisplay {
 public:
  bool begin(std::uint32_t now) {
    constexpr std::size_t minimum_psram = 2u * 480u * 480u * 2u + 256u * 1024u;
    if (!psramFound() || ESP.getFreePsram() < minimum_psram ||
        heap_caps_get_largest_free_block(MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT) < 480u * 480u * 2u)
      return false;
    smartdisplay_init();
    auto* screen = lv_screen_active();
    if (!screen) return false;
    lv_obj_set_style_bg_color(screen, lv_color_hex(0x25252d), 0);
    lv_obj_remove_flag(screen, LV_OBJ_FLAG_SCROLLABLE);
    label(screen, "PIXELPULSE", 18, 18, &lv_font_unscii_16);
    label(screen, "HARDWARE", 18, 54, &lv_font_unscii_16);
    ai_heading_ = label(screen, "AI USAGE", 18, 234, &lv_font_unscii_16);
    lv_obj_set_style_text_color(ai_heading_, lv_color_hex(coral_), 0);
    constexpr const char* names[] = {"CPU", "RAM", "GPU", "DISK"};
    for (unsigned i=0; i<4; ++i) {
      rows_[i] = panel(screen);
      draw_icon(rows_[i], i);
      names_[i] = label(rows_[i], names[i], 45, 9, &lv_font_unscii_16);
      lv_obj_set_style_text_color(names_[i], lv_color_hex(colors_[i]), 0);
      values_[i] = label(rows_[i], "N/A", 135, 6, &lv_font_unscii_16);
      lv_obj_set_style_transform_scale_x(values_[i], 512, 0);
      lv_obj_set_style_transform_scale_y(values_[i], 512, 0);
      lv_obj_set_style_transform_pivot_x(values_[i], 0, 0);
      lv_obj_set_style_transform_pivot_y(values_[i], 0, 0);
      create_segments(rows_[i], segments_[i]);
    }
    for (unsigned i=0; i<2; ++i) {
      providers_[i] = panel(screen);
      auto* title = label(providers_[i], i ? "CLAUDE" : "CHATGPT", 12, 9, &lv_font_unscii_16);
      lv_obj_set_style_text_color(title, lv_color_hex(coral_), 0);
      no_windows_[i] = label(providers_[i], "N/A", 12, 57, &lv_font_unscii_16);
      for (unsigned j=0; j<2; ++j) {
        windows_[i][j] = lv_obj_create(providers_[i]);
        lv_obj_remove_style_all(windows_[i][j]);
        lv_obj_remove_flag(windows_[i][j], LV_OBJ_FLAG_SCROLLABLE);
        duration_[i][j] = label(windows_[i][j], "", 0, 0, &lv_font_unscii_16);
        ai_values_[i][j] = label(windows_[i][j], "N/A", 0, 0, &lv_font_unscii_16);
        create_segments(windows_[i][j], ai_bars_[i][j]);
      }
    }
    status_ = label(screen, "NO ACTIVE SESSION", 18, 405, &lv_font_unscii_16);
    // Navigation visual only. This validated board profile has no touch enabled.
    constexpr const char* tabs[] = {"MAIN", "HW", "AI", "LOG"};
    for (unsigned i=0; i<4; ++i) {
      auto* tab = panel(screen);
      place(tab, {18 + int(i)*111, 432, 105, 36});
      if (i == 0) lv_obj_set_style_bg_color(tab, lv_color_hex(0x51515f), 0);
      auto* name = label(tab, tabs[i], 0, 0, &lv_font_unscii_16);
      lv_obj_center(name);
      if (i != 0) lv_obj_set_style_text_color(name, lv_color_hex(0xa5a5af), 0);
    }
    layout({});
    last_tick_ = last_refresh_ = now;
    initialized_ = true;
    return true;
  }

  void poll(std::uint32_t now, const MainModel& model) {
    if (!initialized_) return;
    lv_tick_inc(now - last_tick_);
    last_tick_ = now;
    if (now - last_refresh_ < 50u) return;
    last_refresh_ = now;
    if (!rendered_ || !same_main_model(last_, model)) {
      if (!rendered_ || ai_count(last_.ai) != ai_count(model.ai) ||
          last_.ai.providers[0].enabled != model.ai.providers[0].enabled)
        layout(model.ai);
      lv_label_set_text(status_, status_label(model.status));
      lv_label_set_text(names_[2], model.gpu_integrated ? "iGPU" : "GPU");
      char disk[] = {model.disk_letter, ':', '\\', 0};
      lv_label_set_text(names_[3], model.disk_letter ? disk : "DISK");
      for (unsigned i=0; i<4; ++i) {
        const auto& m = model.metrics[i];
        if (m.available) lv_label_set_text_fmt(values_[i], "%u%%", unsigned((m.value+5u)/10u));
        else lv_label_set_text(values_[i], "N/A");
        paint(segments_[i], m.available ? m.segments : 0, colors_[i]);
      }
      for (unsigned i=0; i<2; ++i) {
        if (!model.ai.providers[i].enabled) continue;
        bool any = false;
        for (unsigned j=0; j<2; ++j) {
          const auto& w = model.ai.providers[i].windows[j];
          visible(windows_[i][j], w.minutes != 0);
          if (!w.minutes) continue;
          any = true;
          if (w.minutes == 300) lv_label_set_text(duration_[i][j], "5H");
          else if (w.minutes == 10080) lv_label_set_text(duration_[i][j], "WEEKLY");
          else if (w.minutes % 60u == 0) lv_label_set_text_fmt(duration_[i][j], "%luH", static_cast<unsigned long>(w.minutes/60u));
          else lv_label_set_text_fmt(duration_[i][j], "%luM", static_cast<unsigned long>(w.minutes));
          if (w.state == AiReadingState::current) lv_label_set_text_fmt(ai_values_[i][j], "%u%%", unsigned((w.used_x10+5u)/10u));
          else lv_label_set_text(ai_values_[i][j], w.state == AiReadingState::stale ? "STALE" : "N/A");
          paint(ai_bars_[i][j], ai_segments(w), coral_);
        }
        visible(no_windows_[i], !any);
      }
      last_ = model;
      rendered_ = true;
    }
    lv_timer_handler();
  }
 private:
  static lv_obj_t* panel(lv_obj_t* parent) {
    auto* obj = lv_obj_create(parent);
    lv_obj_remove_style_all(obj);
    lv_obj_remove_flag(obj, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_set_style_bg_opa(obj, LV_OPA_COVER, 0);
    lv_obj_set_style_bg_color(obj, lv_color_hex(0x32323c), 0);
    return obj;
  }
  static void place(lv_obj_t* obj, MainRect r) {
    lv_obj_set_pos(obj, r.x, r.y); lv_obj_set_size(obj, r.w, r.h);
  }
  static void visible(lv_obj_t* obj, bool show) {
    if (show) lv_obj_remove_flag(obj, LV_OBJ_FLAG_HIDDEN); else lv_obj_add_flag(obj, LV_OBJ_FLAG_HIDDEN);
  }
  static void create_segments(lv_obj_t* parent, lv_obj_t* (&bars)[16]) {
    for (auto& seg : bars) {
      seg = lv_obj_create(parent); lv_obj_remove_style_all(seg);
      lv_obj_set_style_bg_opa(seg, LV_OPA_COVER, 0);
      lv_obj_set_style_bg_color(seg, lv_color_hex(0x484854), 0);
    }
  }
  static void position_segments(lv_obj_t* (&bars)[16], int width, int x, int y, int height) {
    const int pitch = width / 16;
    for (unsigned j=0; j<16; ++j) place(bars[j], {x+int(j)*pitch,y,pitch-3,height});
  }
  static void paint(lv_obj_t* (&bars)[16], unsigned count, std::uint32_t color) {
    for (unsigned j=0; j<16; ++j)
      lv_obj_set_style_bg_color(bars[j], lv_color_hex(j < count ? color : 0x484854), 0);
  }
  void layout(const MainAiPresentation& ai) {
    const unsigned count = ai_count(ai);
    visible(ai_heading_, count != 0);
    for (unsigned i=0; i<4; ++i) {
      const auto r = hardware_rect(i, count);
      place(rows_[i], r);
      lv_obj_set_pos(values_[i], r.w-84, 6);
      position_segments(segments_[i], r.w-24, 12, 42, 15);
    }
    unsigned rank = 0;
    for (unsigned i=0; i<2; ++i) {
      const bool show = ai.share && ai.providers[i].enabled;
      visible(providers_[i], show);
      if (!show) continue;
      const auto r = provider_rect(rank++, count);
      place(providers_[i], r);
      for (unsigned j=0; j<2; ++j) {
        place(windows_[i][j], {12, 39+int(j)*42, r.w-24, 39});
        lv_obj_set_pos(ai_values_[i][j], r.w-24-42, 0);
        position_segments(ai_bars_[i][j], r.w-24, 0, 21, 12);
      }
    }
  }
  // Original src/index.html 8x8 pixel paths, rasterized by row; GPL-3.0.
  static void draw_icon(lv_obj_t* parent, unsigned metric) {
    constexpr std::uint8_t masks[4][8] = {
      {0x24, 0x7e, 0xff, 0x66, 0x66, 0xff, 0x7e, 0x24},
      {0x00, 0xff, 0x99, 0x99, 0xff, 0xff, 0xaa, 0x00},
      {0x00, 0x7f, 0xe3, 0xeb, 0xe3, 0xff, 0x8a, 0x00},
      {0x3c, 0x7e, 0x42, 0x42, 0x7e, 0x5e, 0x7e, 0x3c}
    };
    for (unsigned y = 0; y < 8; ++y) {
      unsigned x = 0;
      while (x < 8) {
        if (!(masks[metric][y] & (1u << x))) { ++x; continue; }
        const unsigned start = x++;
        while (x < 8 && (masks[metric][y] & (1u << x))) ++x;
        auto* pixel = lv_obj_create(parent);
        lv_obj_remove_style_all(pixel);
        lv_obj_set_pos(pixel, 12 + static_cast<int>(start)*3, 8 + static_cast<int>(y)*3);
        lv_obj_set_size(pixel, static_cast<int>(x-start)*3, 3);
        lv_obj_set_style_bg_opa(pixel, LV_OPA_COVER, 0);
        lv_obj_set_style_bg_color(pixel, lv_color_hex(colors_[metric]), 0);
      }
    }
  }

  static lv_obj_t* label(lv_obj_t* parent, const char* value, int x, int y, const lv_font_t* font) {
    auto* obj = lv_label_create(parent);
    lv_label_set_text(obj, value);
    lv_obj_set_pos(obj, x, y);
    lv_obj_set_style_text_font(obj, font, 0);
    lv_obj_set_style_text_color(obj, lv_color_hex(0xe2e8f0), 0);
    return obj;
  }
  static constexpr std::uint32_t colors_[4] = {0x80a9c7, 0xb5a0d4, 0x9abe9a, 0xd0af75};
  static constexpr std::uint32_t coral_ = 0xd1a393;
  lv_obj_t* rows_[4]{};
  lv_obj_t* names_[4]{};
  lv_obj_t* values_[4]{};
  lv_obj_t* segments_[4][16]{};
  lv_obj_t* ai_heading_{};
  lv_obj_t* providers_[2]{};
  lv_obj_t* no_windows_[2]{};
  lv_obj_t* windows_[2][2]{};
  lv_obj_t* duration_[2][2]{};
  lv_obj_t* ai_values_[2][2]{};
  lv_obj_t* ai_bars_[2][2][16]{};
  lv_obj_t* status_{};
  MainModel last_{};
  std::uint32_t last_tick_ = 0, last_refresh_ = 0;
  bool initialized_ = false, rendered_ = false;
};
} // namespace pixelpulse
#endif

