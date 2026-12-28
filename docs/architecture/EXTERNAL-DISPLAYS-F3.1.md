# F3.1 — External display discovery and integration decision

Status: owner-approved on 2026-12-26 (CI #38: 6/6); no serial I/O or firmware flashing authorized by this decision. Jira PP-170; baseline main CI #36 green.

## Supported device boundary

Windows monitor enumeration (HDMI/DP/USB-C) is not proof that an ESP32 USB serial display is present. The first proposed target is Guition ESP32-4848S040C CIY1, ESP32-S3, 480×480 ST7701 LCD, optional GT911 touch capability based on the board profile. CH340 VID/PID 1A86:7523 identifies only the bridge, not the display. Discover COM interfaces using GUID_DEVINTERFACE_COMPORT (Microsoft: https://learn.microsoft.com/windows-hardware/drivers/install/guid-devinterface-comport). Passive device metadata and hot-plug notifications first; never open arbitrary ports automatically. An explicitly selected candidate may be opened exclusively for a bounded read/handshake after user consent; activate only after a supported versioned PixelPulse protocol identity and capabilities are confirmed. Persist consent per identity, not COM number. Unknown devices, disconnects, timeouts and busy ports must not activate output. Do not auto-flash, send arbitrary commands or expose credentials. Generic Windows monitors are separate potential future adapters.

## Settings / accessibility

External Displays section after Accessibility, before future AI Usage and Version. Always navigable; when no compatible display is detected, show a plain status and a Rescan control, with device-specific settings unavailable. Candidate found: show identity and Connect/Verify action. Confirmed: connection status, display enable/disable, always use as viewer, supported pages, refresh setting and brightness only if advertised and validated. Touch-only features appear only if validated capability exists. Local desktop remains functional without device. All new labels localized and keyboard accessible. No automatic connection before opt-in. Use clear stale and disconnect indicators.

## Repository boundaries

- `src-tauri/src/external_display/`: host discovery, identity, protocol, session worker, capabilities, presentation adapter, transport tests; independent from hardware collectors.
- `src/ui/external-display/`: Settings view and typed commands; existing application shell remains the entry point.
- `protocol/v1/`: message schema, fixtures and compatibility rules, bounded framing and limits.
- `firmware/esp32/`: PlatformIO source, board profile, manifest, touch/LCD/rendering and protocol adapters, reproducible build and license notices; never commit builds, secrets or machine-specific COM settings.
- `tests/external-display/`: mock transport, malformed frames, disconnect/reconnect, version/capability mismatch and resource benchmarks.
- `docs/architecture/`: ADRs, support matrix, setup and rollback.

A modular monorepo keeps host, firmware and shared version contract together but preserves independent build/test boundaries. One Store package must contain any necessary host-side runtime and authorized bundled assets; no user build. Firmware installation/upgrade separately gated by device identity and explicit consent; no implicit firmware write on application install.

## Performance and reliability gate

Use the existing hardware cache, one sample source, one bounded latest-snapshot output slot, event-driven detection, one worker, finite read/write timeouts, no busy polling and backoff on failures. Initial reference transport: 115200 8N1, 1 Hz, DTR/RTS disabled where supported. Only send when paired and enabled, discard intermediate samples on backpressure. Include paused/stale state in outgoing presentation; never report unavailable metrics as zero. Evaluate CPU process + system, private/working set memory, handle count, serial throughput and reconnect behavior versus baseline with no device, device idle, connected at 1 Hz and candidate faster interval, unplug/replug and long-run. Report measured median/p95 and process deltas; no overhead guarantee until real measurement. Test on owner's device before support claim.
