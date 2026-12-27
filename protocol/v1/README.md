# PixelPulse USB-serial verification protocol v1

Status: one-shot host verification is integrated in the F3.7 candidate; F3.8 adds a portable firmware-side reference responder and bounded UART adapter. F3.9 adds a verification-only board entry point and build target; F3.10 physically validated the verification-only image on one CIY1 board; F3.12 validated persistent pairing and revalidation. No metrics are sent by that image.

Transport reference: 115200 baud, 8 data bits, no parity, 1 stop bit (8N1); DTR and RTS disabled; exclusive access. The board's library emits logs onto the same CH340 channel. The Windows adapter must enforce exclusive access and finite deadlines; no reset lines, firmware writes or arbitrary probing. Initial data streaming remains a separate protocol extension.

Each protocol frame starts with ASCII `PP1 `, followed by a single UTF-8 JSON object and LF (CRLF accepted). Maximum 512 bytes before LF (including prefix and optional CR). Host ignores non-prefixed lines (including oversized logs), rejects malformed or oversized prefixed lines, and accepts a reply only for the current challenge. Maximum 64 KiB received across one verification attempt; global timeout 3 s, no automatic retries. Do not emit unsolicited prefixed output during verification.

## Request

```json
{"type":"hello","version":1,"nonce":"00112233445566778899aabbccddeeff"}
```

The example nonce is for tests only. The native host supplies a fresh OS-random 128-bit challenge for each attempt as 32 lower-case hexadecimal digits. It is a correlation token, not authentication.

## Response

```json
{"type":"hello_ack","version":1,"nonce":"00112233445566778899aabbccddeeff","board":"esp32-4848s040c-ciy1","device_id":"test-001","firmware":"1.0.0","capabilities":{"width":480,"height":480,"touch":true,"brightness":true}}
```

All fields required; no additional/duplicate fields. The current target is the CIY1 board profile, 480 × 480. Device ID and firmware tokens must contain ASCII alphanumeric characters, dots, underscores or hyphens only (max 64 and 32 respectively). Device ID is self-reported; define a stable local firmware identity before pairing. Capability booleans are declarations, not measured functionality. A valid reply does not imply a verified physical board, authenticity, persistent pairing or permission to send metrics. Do not store credentials or user-specific data in this protocol.

## State transitions

Candidate (passive scan) → explicit one-shot user consent bound to exact candidate + scan revision → fresh presence check → exclusive transport → hello → correlated compatible response → close port and return compatibility metadata. On stale inventory, denial, occupied port, timeout, disconnect, malformed/incompatible frame or response limit: fail closed, release transport if opened, no automatic retry. Every completed rescan invalidates outstanding consent; native adapter must revalidate immediately prior to actual open. For the existing implementation, the host opens a port only for one-shot verification or bounded revalidation of a previously paired identity; the firmware-side reference tests use a mock UART.

The fixture files are synthetic, not captured device traffic. The reference responder accepts the canonical unescaped ASCII JSON keys and values emitted by the host, with arbitrary field order and JSON whitespace outside strings. Escaped spellings are intentionally not accepted by this narrow verification grammar. Physical testing must prove actual timeout enforcement, DTR/RTS behavior, serial interoperability and resource impact before enabling output.

## Telemetry extension

See [Telemetry extension v1](TELEMETRY.md) for the F3.13.1 contract and synthetic test vectors. Existing hello/hello_ack frames remain unchanged. Pairing is not permission to send metrics; separate opt-in, negotiation and subsequent runtime and physical gates are required.
