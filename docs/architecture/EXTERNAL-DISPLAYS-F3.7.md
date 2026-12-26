# F3.7 — Explicit device compatibility verification

Jira PP-167 / PP-170 / PP-171 / PP-172. Owner accepted F3.6 / CI #45. Original schedule preserved.

- External Displays remains passive until a user selects a candidate, checks explicit one-attempt consent and invokes Verify compatibility. No selected candidate or consent by default. Consent is reset on selection change, attempt and discovery revision change.
- The Settings-only command uses the existing revision-bound worker and native exclusive transport; it runs outside the UI thread. While an accepted attempt is pending the command waits with a 75 ms sleeping interval, no idle polling or frontend timer. A driver call can exceed the nominal three-second protocol deadline; no second attempt may start until the native worker exits.
- Localized, non-color status distinguishes compatible reply, denied, busy, stale, disconnected, timeout, invalid/incompatible or unavailable. Discovery changes invalidate outdated UI results. Closing a view suppresses its UI result; the previously authorized attempt can finish safely. Only sanitized COM labels are shown; the internal interface ID is passed to the command, not rendered.
- Success indicates protocol compatibility only, not authentication, persistent pairing, streaming or activation. The transport closes after one attempt. No firmware writing, automatic retry, persisted consent or new dependency.
- Local Node 26.15.1: 18/18 accessibility/model contracts; targeted strict TypeScript check passed, and rustfmt applied to changed Rust files. Full Windows locked build, Rust tests, Clippy, CodeQL and package smoke remain CI gates. No physical device or new manual screen-reader test performed.

## RustSec residual review (CI #45)

Source: https://github.com/renahangil/pixelpulse/actions/runs/51984874408 — 474 locked crates, 10 allowed warnings. No dependency modifications in F3.7.

| Crate | Locked version | Finding | Immediate parent(s) / recommendation |
|---|---|---|---|
| chrono | 0.4.45 | RUSTSEC-2026-0543, unmaintained | serde_with; update upstream or feature audit; no patched version in audit |
| proc-macro-error | 1.0.4 | RUSTSEC-2024-0370, unmaintained | glib-macros / gtk3-macros; upstream GTK migration |
| zbus_names | 4.3.5 | RUSTSEC-2026-0371, unmaintained | zbus / zbus_macros; Tauri opener chain |
| zvariant | 5.15.1 | RUSTSEC-2026-0370, unmaintained | zbus / zbus_macros / zbus_names; coordinated upstream update |
| zvariant_derive | 5.15.1 | RUSTSEC-2026-0372, unmaintained | zvariant; coordinated upstream update |
| glib | 0.18.5 | RUSTSEC-2024-0429, unsound | GTK/WebKitGTK family; >=0.20.0 patched, incompatible major-minor upgrade for 0.x; do not force |
| pin-project-lite | 0.2.17 | yanked | tokio, futures-util and others; candidate for targeted compatible lock update |
| serde | 1.0.229 | yanked | direct and widespread; update coherently with serde_core and serde_derive |
| serde_core | 1.0.229 | yanked | serde, serde_json and others; coordinated update |
| serde_derive | 1.0.229 | yanked | serde, serde_core and url; coordinated update |

The lockfile spans targets; verify Windows and host build dependency graphs using cargo tree --locked --target x86_64-pc-windows-msvc and reverse edges before classifying exposure. A yank alone does not identify a security flaw or explain why a version was withdrawn. Prefer a narrowly scoped lock update of the four yanked entries, checking the actual non-yanked registry versions and all existing advisory gates. Keep the rest as tracked residuals pending upstream options or evidence; no blanket assurance. See https://doc.rust-lang.org/cargo/commands/cargo-yank.html and https://rustsec.org/advisories/RUSTSEC-2024-0429.html.
