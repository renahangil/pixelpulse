// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#ifdef PIXELPULSE_CIY1_MAIN
#include <Arduino.h>
#include <esp32_smartdisplay.h>
#include <esp_heap_caps.h>
#include "pp_main_model.hpp"

namespace pixelpulse {
// Single owner on the Arduino loop. No LVGL calls from UART callbacks.
class MainDisplay {
 public:
  bool begin(std::uint32_t now) {
    // At least panel + LVGL full RGB565 buffers, plus margin. Never fall back to internal RAM.
    constexpr std::size_t minimum_psram = 2u * 480u * 480u * 2u + 256u * 1024u;
    if (!psramFound() || ESP.getFreePsram() < minimum_psram ||
        heap_caps_get_largest_free_block(MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT) < 480u * 480u * 2u)
      return false;
    smartdisplay_init(); // LCD profile has no touch, LED, relay or audio flags.
    auto* screen = lv_screen_active();
    if (!screen) return false;
    lv_obj_set_style_bg_color(screen, lv_color_hex(0x171a22), 0);
    lv_obj_set_style_text_color(screen, lv_color_hex(0xe2e8f0), 0);
    lv_obj_remove_flag(screen, LV_OBJ_FLAG_SCROLLABLE);
    label(screen, "PIXELPULSE", 24, 15, &lv_font_unscii_16);
    constexpr const char* names[] = {"CPU", "RAM", "GPU", "DISK"};
    for (unsigned i=0; i<4; ++i) {
      const int y = 65 + static_cast<int>(i) * 92;
      auto* row = lv_obj_create(screen);
      lv_obj_set_pos(row, 20, y);
      lv_obj_set_size(row, 440, 82);
      lv_obj_remove_flag(row, LV_OBJ_FLAG_SCROLLABLE);
      lv_obj_set_style_pad_all(row, 0, 0);
      lv_obj_set_style_radius(row, 4, 0);
      lv_obj_set_style_bg_color(row, lv_color_hex(0x20242e), 0);
      lv_obj_set_style_border_color(row, lv_color_hex(0x343a46), 0);
      auto* name = label(row, names[i], 12, 8, &lv_font_unscii_16);
      lv_obj_set_style_text_color(name, lv_color_hex(colors_[i]), 0);
      values_[i] = label(row, "N/A", 275, 4, &lv_font_montserrat_28);
      for (unsigned j=0; j<18; ++j) {
        auto* seg = lv_obj_create(row);
        lv_obj_remove_style_all(seg);
        lv_obj_set_pos(seg, 12 + static_cast<int>(j)*23, 50);
        lv_obj_set_size(seg, 19, 17);
        lv_obj_set_style_bg_opa(seg, LV_OPA_COVER, 0);
        lv_obj_set_style_bg_color(seg, lv_color_hex(0x343a46), 0);
        segments_[i][j] = seg;
      }
    }
    status_ = label(screen, "NO ACTIVE SESSION", 24, 442, &lv_font_unscii_16);
    last_tick_ = last_refresh_ = now;
    initialized_ = true;
    return true;
  }

  void poll(std::uint32_t now, const MainModel& model) {
    if (!initialized_) return;
    lv_tick_inc(now - last_tick_);
    last_tick_ = now;
    // Limit UI work to 20 Hz and update objects only when snapshot/state changes.
    if (now - last_refresh_ < 50u) return;
    last_refresh_ = now;
    if (!rendered_ || !same_main_model(last_, model)) {
      lv_label_set_text(status_, status_label(model.status));
      for (unsigned i=0; i<4; ++i) {
        const auto& m = model.metrics[i];
        if (m.available) lv_label_set_text_fmt(values_[i], "%u.%u%%",
          static_cast<unsigned>(m.value / 10), static_cast<unsigned>(m.value % 10));
        else lv_label_set_text(values_[i], "N/A");
        for (unsigned j=0; j<18; ++j)
          lv_obj_set_style_bg_color(segments_[i][j],
            lv_color_hex(m.available && j < m.segments ? colors_[i] : 0x343a46), 0);
      }
      last_ = model;
      rendered_ = true;
    }
    lv_timer_handler();
  }
 private:
  static lv_obj_t* label(lv_obj_t* parent, const char* value, int x, int y, const lv_font_t* font) {
    auto* obj = lv_label_create(parent);
    lv_label_set_text(obj, value);
    lv_obj_set_pos(obj, x, y);
    lv_obj_set_style_text_font(obj, font, 0);
    lv_obj_set_style_text_color(obj, lv_color_hex(0xe2e8f0), 0);
    return obj;
  }
  static constexpr std::uint32_t colors_[4] = {0x80a9c7, 0xb5a0d4, 0x9abe9a, 0xd0af75};
  lv_obj_t* values_[4]{};
  lv_obj_t* segments_[4][18]{};
  lv_obj_t* status_{};
  MainModel last_{};
  std::uint32_t last_tick_ = 0, last_refresh_ = 0;
  bool initialized_ = false, rendered_ = false;
};
} // namespace pixelpulse
#endif
