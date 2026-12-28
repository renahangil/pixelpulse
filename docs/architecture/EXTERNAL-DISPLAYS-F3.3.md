# F3.3 — Versioned protocol and consent-gated verification prototype

Jira PP-170 and PP-171. F3.2 accepted by owner after CI #39 (6/6). Dates remain the original baseline.

## Scope
Host-side protocol codec and transport abstraction only. See [protocol v1](../../protocol/v1/README.md). Design from validated ESP32 skill serial reference: CH340 USB serial, 115200 baud, same channel as library logs; 1 Hz tested historically on the board, not yet for PixelPulse protocol. DTR/RTS disabled; exclusive port access. The Rust prototype takes a one-shot consent bound to a candidate plus discovery revision and caller-provided nonce. All rescan results invalidate prior approval. A transport mock verifies one bounded attempt, no retry, deterministic handle release, fixed hello only, and explicit error states.

## Limits and remaining work
No native serial adapter, physical port open, firmware, persistent preferences, actual Settings consent action, live metrics or automatic reconnect in this gate. The public Rust module is an integration seam, not a new Tauri command. Future native factory must enforce deadline at OS call boundaries, revalidate presence before open, generate a fresh nonce via OS entropy, and handle busy/removal without resetting the board. The protocol is a compatibility handshake, not cryptographic device authentication. Actual device identity, physical timeout/throughput, firmware implementation and capabilities remain pending; no support claim. Next phase only after human approval. 

Local isolated Rust harness: 14/14 passed (4 discovery regressions and 10 protocol/session tests); Clippy --tests -D warnings passed. This offline harness used the locally cached serde_json 1.0.154, not the repository's locked dependency versions; the application lockfile is unchanged and the full locked CI is the release gate. No real serial I/O performed.
