# ESP32 verification core (F3.8)

This directory contains the portable C++17 reference implementation and a
build-only verification firmware for the CIY1 ESP32-4848S040C profile. It is
not a production firmware release; physical installation needs owner approval. It is separated from the Windows
application and its Store package; no firmware tools or compilation are required
from a Windows end user. No third-party dependency was added.

- `include/pp_verification.hpp`: bounded byte-by-byte verification responder.
- `include/pp_serial_adapter.hpp`: Arduino-like UART polling wrapper; bounded
  read/write per call, one pending reply, partial-write handling, no flush.
- `tests/verification_test.cpp`: native executable with synthetic protocol
  cases, boundary and recovery tests and a mock UART with backpressure.

Use `g++ -std=c++17 -Wall -Wextra -Wpedantic -Werror -I firmware/esp32/include firmware/esp32/tests/verification_test.cpp -o verification_test`
and run the resulting executable, or use MSVC with equivalent warning settings.
These are host-native tests, not board validation.

The F3.9 board entry point initializes UART0 via Arduino Serial at 115200 8N1,
derives a stable local device ID from the factory MAC using domain-separated
SHA-256 (the raw MAC is not sent), and calls `SerialAdapter::poll(Serial)`
with cooperative sleep. The identity is self-reported, not authentication. Only declare touch and
brightness when the respective features are initialized and supported.
The default is false for both. The model identifier and 480 x 480 geometry are
specific to the CIY1 profile; do not use this core to claim other board support.
The verification firmware does not initialize the LCD, touch controller,
backlight, relays, LED, Wi-Fi, BLE or filesystem. Width/height describe the
board profile, not an active display. Both capability booleans are false.

No pairing persistence, authentication, streaming, physical firmware installation,
physical latency, resource measurement or hardware interoperability is proven
here. The reply is self-reported. The production provisioning and physical
tests are separate approval gates; do not flash on the basis of this prototype.

## F3.9 build only

PlatformIO Core 6.2.0, platform espressif32@6.9.0, Arduino ESP32 2.0.17.
The project-local board profile is a minimal verification-only description
derived from the previously validated CIY1 N16R8 configuration: ESP32-S3,
16 MB QIO flash, OPI PSRAM, 80 MHz flash and default 16 MB partition table
(6.25 MiB app partition). It intentionally omits all LCD/touch/relay pin
definitions. The SDK provides mbedTLS SHA-256; no application library or
network service is introduced. Arduino-ESP32 and its SDK/toolchain retain
their upstream licensing; reconcile firmware redistribution notices before
shipping any binary.

From this directory run `pio run -e ciy1-verification` (build only).
On Windows use a short writable PlatformIO core directory when required;
do not overwrite the owner's existing validated project or cache. Build
outputs are excluded from Git and are not attached to GitHub Releases or
included in the MSIX. CI runs the build without connected hardware. F3.10
retains the verification-only candidate as a temporary PR Actions artifact
for 14 days, with a SHA-256 manifest and provenance metadata; remove test
artifacts during authorized release cleanup.

## Physical installation gate (not authorized by build success)

Before any upload: obtain explicit owner consent, verify the actual device
model/revision and exclusive CH340/COM port, inspect the existing firmware
and agree a recovery/backup path. Record the exact image SHA-256 and
partition compatibility. A verification-only image replaces the running
application and does not display metrics; confirm that effect first.
Perform only the approved physical test on the identified board, then
verify handshake, disconnect/reconnect, resource use and recovery.
Never erase the whole flash or overwrite the installed application
without separate authorization and a confirmed recovery route.

## F3.10 candidate integrity and recovery preparation

`tools/candidate.py` stages exactly three build images and a provenance
record from the CI runner, then verifies the SHA-256 manifest.
`tests/candidate_test.py` covers valid, corrupted, missing, empty,
unexpected and already-existing files and invalid/changed metadata.
Run `python tests/candidate_test.py` from this directory. For an extracted
CI artifact, run `python tools/candidate.py verify <candidate-directory>`
and compare the source SHA and run ID against the successful PR CI.
A hash is an integrity check, not a digital signature or authorization.

See [F3.10 preparation gate](../../docs/architecture/EXTERNAL-DISPLAYS-F3.10.md).
The images include bootloader and partitions for comparison purposes;
do not assume they should all be written. No upload steps are provided
until the existing partition layout, exact device and recovery are verified.

## F3.13.3 — telemetry receiver (build-only)

The separate `ciy1-telemetry` environment builds firmware `0.2.0-telemetry`; `ciy1-verification` remains available. Receiver and bounded serial adapter are independent of LCD/touch/backlight and accept the PP1 contract, with nonce negotiation, strictly increasing sequences, expiry, stop and fail-closed handling. No display rendering, metrics collection or firmware upload is introduced. CI builds both targets, reports static RAM and flash, and archives SHA-256-verified candidates. A physical test requires separate authorization, exact application range and rollback verification from the existing full backup. Pairing with a different firmware version requires fresh verification. No live UART or dynamic memory measurement is claimed.
