# F3.4 — Windows native serial transport prototype

Jira PP-170 / PP-171. Owner approved F3.3 after CI #41 (6/6). Original schedule retained.

- Private native factory, exposed only through the Rust consent-gated one-shot verification seam. No Tauri command, device auto-open, persistent session, telemetry, retry, firmware or provisioning.
- Re-enumerates present COM interfaces and matches the exact candidate before opening its OS interface path, never an arbitrary COM alias. Windows file handle is exclusive (share mode zero), existing-only, closed by RAII on all returns. No extra dependency version or lockfile change; enable existing Windows bindings for Communication and Cryptography.
- Configure 115200 8N1 with binary mode only; DTR/RTS disabled in DCB, no CTS/DSR/XON/XOFF flow control or explicit signal toggles. Opening a physical COM device may itself alter signals before configuration, depending on driver; do not claim reset-free behavior.
- CNG system-preferred RNG supplies 128-bit fresh nonce. This correlates replies, not authentication. COMMTIMEOUTS uses finite remaining read/write budgets, no busy retry or zero-timeout read; elapsed checks around each operation reject late completion. Driver enumeration/open/configuration and synchronous I/O are not guaranteed hard real-time or cancellable by these checks: dedicated worker integration and physical timeout/cancellation evidence are required before exposure.
- Error mapping for busy/access denied, removal, timeout, generic I/O. Zero-byte timed read is timeout. Passive scan + opening has an unavoidable race; no durable identity claim. No hardware opened by automated tests.
- Local isolated Windows harness: 21/21 tests, strict Clippy tests passed; existing 16 protocol/discovery/Windows tests and 5 native tests (DCB, finite budget, OS nonce, code mapping, absent candidate). PR CI validates production lockfile; isolated harness uses cached serde_json 1.0.154, not production lock.
- Further validation: actual reference board, driver behavior, removal/timeout, sustained performance, worker lifecycle, Settings consent, firmware and persistent pairing. No support claim or next phase until approval.

References: https://learn.microsoft.com/en-us/windows/win32/devio/communications-resource-handles ; https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-dcb ; https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-commtimeouts ; https://learn.microsoft.com/en-us/windows/win32/api/bcrypt/nf-bcrypt-bcryptgenrandom .
