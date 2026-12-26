# F3.8 — Portable firmware-side verification reference

Jira PP-167 / PP-170 / PP-171 / PP-172. Owner accepted F3.7.1 / CI #48
and the six residual warnings. Original schedule preserved.

The approved V0.17 plan does not enumerate this substep: after host-side
verification, this checkpoint isolates its device-side counterpart.
See [firmware structure](../../firmware/esp32/README.md) and
[protocol](../../protocol/v1/README.md).

- Fixed 512-byte input and bounded reply; strict canonical ASCII v1 grammar,
  duplicate/missing/unknown fields rejected. Overlong input discarded until LF.
- No dynamic allocation in the core, no timers, no background work, no
  unsolicited reply. One queued response; at most 256 bytes read and written
  per poll, partial writes preserved, no busy wait.
- Device ID and firmware version validated and copied; touch and brightness
  false unless explicitly declared by a future board entry point.
- Native C++ suite uses shared wire fixtures and a synthetic UART. It does not
  represent a physical serial session. CI retains its six existing check names;
  the cross-platform protocol test runs on the existing Linux audit runner.
- No Windows runtime, package, Cargo/npm dependencies or GPIO change. No device
  flashed, no release created, no actual CPU/RAM/serial timing claims.

Before enabling external monitoring: build and integrate the board entry point
with the validated CIY1 configuration; test real USB disconnect/reconnect,
device identity, touch/brightness, latency, host and embedded resource use;
test safe provisioning/rollback. A valid handshake is not authentication.

Local validation: MSVC 18.13.2 developer environment, C++17, /W4 /WX, 45 assertions passed including the exact shared request and reply fixtures. Full Windows application regression and GCC execution remain CI gates.
