# F3.9 — CIY1 verification-only board build

Owner accepted F3.8 and CI #49. Jira PP-167 / PP-170 / PP-171 / PP-172 /
PP-186. Original planned dates remain unchanged.

## Scope and controls

- Integrate the F3.8 responder into a minimal Arduino ESP32-S3 application.
  Use the previously validated CIY1 hardware profile: N16R8, 16 MB QIO flash,
  OPI PSRAM, default 16 MB partitions, 240 MHz CPU, UART0 through CH340.
  The local board JSON is purpose-written from the verified configuration
  and deliberately excludes display, touch, LED and relay pin definitions.
- PlatformIO Core 6.2.0, espressif32 6.9.0; Arduino ESP32 2.0.17.
  Existing SDK mbedTLS SHA-256 provides a self-reported stable local
  device identifier; transmit a domain-separated 128-bit digest prefix,
  not the raw factory MAC. This is linkable, not authentication or a secret.
- Set explicit 1024-byte RX and 512-byte TX buffer sizes before opening
  Serial at 115200 8N1. If identity or buffer setup fails, do not respond.
  The loop uses existing bounded parser/adapter plus cooperative sleep.
  No LCD/touch/backlight/LED/relay, networking, streaming, persistence or
  provisioning. Both capability booleans remain false.
- No firmware binaries in Git, Releases or the MSIX. CI only executes
  `pio run` against the target (no upload or monitor). The candidate
  retains the six existing CI check names. The embedded build step uses a
  separate Python venv and pinned PlatformIO Core; it does not affect the
  Windows runtime or application lockfiles.

## Local build evidence and limitation

Local Windows verified the previously validated CIY1 profile and PlatformIO
Core 6.2.0. Original C:\pio cache could not be written by the sandbox
(platforms.lock permission denied). An isolated copied cache resolved
platform 6.9.0, Arduino 3.20017.241212+sha.dcc1105b, esptool 4.5.1 and
Xtensa 8.4.0+2021r2-patch5, and selected ESP32-S3, 320 KiB RAM and 6.25 MiB
application partition. Bootloader image and partitions were generated
locally, but the Xtensa compiler failed to launch (Windows invalid system
DLL relocation, reproduced with compiler --version). The application build
did not complete locally; no RAM/flash usage or valid application image is
claimed. The Linux CI build is the required actual compile gate.

## Physical approval gate

No serial port was opened, no device was flashed, no firmware erased.
Before any upload confirm the exact connected board/revision and owner
approval, existing firmware/partition layout, recovery or backup procedure,
and hash of the exact compiled candidate. The verification-only image
would replace the running application and would not show metrics.
See [firmware README](../../firmware/esp32/README.md).
