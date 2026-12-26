// SPDX-License-Identifier: GPL-3.0-only
#include <Arduino.h>
#include <mbedtls/sha256.h>
#include "pp_serial_adapter.hpp"

#if !defined(PIXELPULSE_CIY1_VERIFICATION) || !defined(CONFIG_IDF_TARGET_ESP32S3) || ARDUINO_USB_CDC_ON_BOOT
#error "Verification firmware requires the CIY1 ESP32-S3 UART0 profile."
#endif

namespace {
constexpr char version[] = "0.1.0-verify";
constexpr unsigned long baud = 115200;
constexpr std::size_t rx_buffer = 1024;
constexpr std::size_t tx_buffer = 512;
char device_id[33]{};
bool ready = false;

// Derive a stable, domain-separated, local identifier without transmitting the
// raw factory MAC. This is a self-reported correlation label, not authentication.
bool make_device_id() {
  constexpr char domain[] = "PixelPulse/CIY1/verification/v1";
  std::uint8_t input[sizeof domain - 1 + 6]{};
  std::memcpy(input, domain, sizeof domain - 1);
  const std::uint64_t mac = ESP.getEfuseMac();
  if (mac == 0) return false;
  for (std::size_t i = 0; i < 6; ++i)
    input[sizeof domain - 1 + i] = static_cast<std::uint8_t>(mac >> (8 * i));
  unsigned char digest[32]{};
  if (mbedtls_sha256_ret(input, sizeof input, digest, 0) != 0) return false;
  constexpr char hex[] = "0123456789abcdef";
  for (std::size_t i = 0; i < 16; ++i) {
    device_id[i * 2] = hex[digest[i] >> 4];
    device_id[i * 2 + 1] = hex[digest[i] & 15];
  }
  device_id[32] = '\0';
  return true;
}
} // namespace

void setup() {
  // No LCD, backlight, touch, LED, relay, Wi-Fi, BLE, filesystem or NVS writes.
  // UART0 is the existing CH340 path of the validated board profile.
  if (!make_device_id()) return;
  if (Serial.setRxBufferSize(rx_buffer) < rx_buffer ||
      Serial.setTxBufferSize(tx_buffer) < tx_buffer) return;
  Serial.begin(baud, SERIAL_8N1);
  ready = true;
}

void loop() {
  if (ready) {
    static pixelpulse::SerialAdapter adapter(device_id, version);
    adapter.poll(Serial);
  }
  // Cooperative sleep; physical latency and resource usage are future tests.
  delay(1);
}
