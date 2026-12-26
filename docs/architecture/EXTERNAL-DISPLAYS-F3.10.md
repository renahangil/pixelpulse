# F3.10 — Verification candidate and recovery preparation

Owner accepted F3.9 and CI #50. Jira PP-167 / PP-170 / PP-171 /
PP-172 / PP-186. Original schedule unchanged.

## F3.10.1 — Device identification

The validated reference profile is ESP32-4848S040C CIY1, ESP32-S3 N16R8,
16 MB Flash, 8 MB PSRAM, CH340 USB-to-UART (VID:PID 1A86:7523), 480x480.
The current session cannot confirm a connected physical device:
passive Windows enumeration was unavailable or returned no ports.
Owner must confirm the previously tested physical board and current COM
port before any serial operation. CH340 VID/PID alone is not proof of
the board model. No port opened by this checkpoint.

## F3.10.2 — Recovery plan (preparation only)

A previous local CIY1 build was found and three images copied to an
isolated local recovery-reference directory with matching SHA-256 hashes.
A previous build is not evidence of the firmware currently installed.
Do not treat it as a complete device backup or publish its binaries.

Before any write, confirm the device's actual flash capacity, current
partition layout, bootloader/secure boot/flash encryption state and
whether authorized readback is supported. Agree on an exclusive COM
session, stable power supply, safe low-voltage USB connection, and
temporary interruption/reset. Use the same device for any recovery.
With separate owner approval, obtain a complete read-only flash backup
and verify byte count, SHA-256, and repeat-read consistency before writing.
Keep this backup privately, off GitHub: it may contain credentials or
other device-specific data. If readback is blocked or inconsistent,
stop and obtain an independently confirmed recovery image/procedure;
do not disable security or erase flash to work around it.

## F3.10.3–4 — Build and integrity

CI #50 (F3.9) compiled in 38.26 s; static RAM 19,776 / 327,680 bytes
(6.0%), application Flash 265,873 / 6,553,600 bytes (4.1%). It did not
retain a firmware artifact. New CI uses the same build target and
creates a temporary PR Actions artifact containing firmware.bin,
bootloader.bin, partitions.bin, build.json and SHA256SUMS. The metadata
records checkout SHA (PR merge), PR source SHA, run ID, run attempt and
image sizes/hashes. The independent sha256sum check and offline Python
verifier must succeed. Only retain for 14 days; include in authorized
test-artifact cleanup. No GitHub Release, no Store package alteration,
no upload to physical hardware. Native tests: 8/8 on Windows Python
with writable workspace TEMP; initial sandbox TEMP directory denied
writes. This is not a signed distribution artifact.

## F3.10.5 — Approval gate

The diagnostic firmware does not render display, touch, brightness or
metrics; booting it may leave the display blank. Before any physical
write, require all six CI checks, extracted candidate hash verification,
exact board/COM confirmation, secure-state and partition verification,
a confirmed recovery plan and express owner approval of the exact image
and proposed target partition. Do not run a generic full-flash upload or
whole-chip erase. A build succeeding does not authorize a hardware write.
No upload, erase or recovery operations have been executed in F3.10.
