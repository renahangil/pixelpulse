# F3.2 — Passive COM discovery

Jira PP-171; PP-170 remains open for physical validation. F3.1 design approved, CI #38 green. No change to the planned dates.

## Implementation boundary
- Native Windows Configuration Manager enumerates only present GUID_DEVINTERFACE_COMPORT interfaces; query device instance ID and optional serial port name. Missing metadata is not proof of compatibility. The opaque interface path is a transient local key, not a durable identity or permission.
- Recognize VID 1A86 / PID 7523 using exact USB instance-ID tokens only. A bridge candidate is **not a verified display**; generic HDMI/DP monitors and other serial devices are not activated.
- Subscribe before initial enumeration using CM_Register_Notification; arrival/removal schedules a full reconciliation. Capacity-one channel coalesces notifications; no timer, busy loop, serial reads or writes. Manual rescan available; report degraded notification registration separately. Removal or failed scan clears stale candidates. No application startup failure when discovery is unavailable.
- Settings-only native commands: get_external_displays, rescan_external_displays; event external-displays-changed carries no device identifier or payload. No user-facing configuration UI yet. Data stays local. No new package dependency, only existing Windows binding features.
- Bounded retries and memory for Windows list and property metadata. Callback never blocks or dereferences device event data; unregister before context drop. Stop worker on exit.

## Tests and gates
OS-independent tests cover exact USB matching, unknown/missing metadata, case-insensitive duplicate interface reconciliation, removal, port renumbering, missing port name, and distinction between an empty and failed scan. CI Windows compiles the actual Windows adapter, tests the core and existing regression suite. Actual hot-plug/CH340 property availability on owner's board, resource usage, driver differences, pairing, exclusive access and protocol handshake remain unverified; no support claim. F3.3 only after owner approves evidence. No firmware flashing.

References:
- https://learn.microsoft.com/windows-hardware/drivers/install/guid-devinterface-comport
- https://learn.microsoft.com/windows-hardware/drivers/install/registering-for-notification-of-device-interface-arrival-and-device-removal
- https://learn.microsoft.com/windows-hardware/drivers/serports/device-interface-publication-sercx

Local Windows isolated harness: 7/7 tests passed, including actual passive enumeration (0 present COM interfaces / 0 candidates in that environment), register/unregister, overflow/coalescing callback test, and strict Clippy on the test targets. No physical board attached to that observed inventory. Full project CI remains required.
