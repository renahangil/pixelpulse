# F3.5 — Single-flight verification worker

Jira PP-170 / PP-171. Owner approved F3.4 after CI #43 (6/6). Original dates retained.

## Scope and lifecycle
- Discovery owns a lazy, single-flight worker (Windows only). Internal Rust methods request, poll, cancel; no Tauri command or UI action yet. No automatic start, serial traffic, retry, polling timer, persistent pairing or firmware.
- A request supplies the exact selected interface, displayed discovery revision and explicit approval; stale or denied requests fail before spawning. The worker clones the latest inventory immediately before verification; no inventory lock is held during native I/O. Existing consent and native presence checks remain authoritative.
- At most one attempt is in flight per Discovery; repeated requests are rejected as busy, not queued. Poll returns Pending until the thread completes and consumes a terminal result once. Successful compatibility metadata is NOT a connected or trusted state; stale revision or cancelled results are discarded.
- Cancel marks an attempt as cancelled and suppresses its result. It does not interrupt a driver call already in progress or free the slot until the attempt completes. Shutdown rejects new requests and never waits for the serial worker on the UI/exit path. The process ultimately releases native handles; real driver cancellation, removal and shutdown latency remain unverified. The discovery worker has its existing lifecycle.
- No new package dependency or lockfile change. Local isolated Windows harness: 26/26 tests (21 existing, five worker tests), Clippy strict and module-tree rustfmt check passed. The harness uses cached serde_json 1.0.154, not the production lock; project integration is CI-gated.
- Remaining: actual UI consent gate, physical board and firmware, persistence/reconnect, cancel-driver behavior, benchmarking and release readiness. No physical I/O or flash in tests.

