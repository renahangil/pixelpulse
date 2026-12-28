# F3.7.1 — Dependency remediation and target migration matrix

Date: 2026-12-26. Owner accepted F3.7.1; CI #46 passed all six checks at d5f378e1ef3e46a0fba0e864b07ede0a6426284d (18 frontend contracts, 43 Rust tests, signed LocalTest MSIX smoke). No schedule change, merge, release or new feature phase.

## Approved patch updates

Cargo generated the exact following delta in the isolated read-only resolver run [51989973791](https://github.com/renahangil/pixelpulse/actions/runs/51989973791), using `cargo update -p pin-project-lite --precise 0.2.19` and `cargo update -p serde --precise 1.0.230`. The latter resolved the Serde family together. Four package versions and their checksums changed; no other package, direct dependency, feature, or source code changed. The locally reconstructed lockfile hash matched Cargo's output: `b8249cdcc143365c86fd71763da8d33385362f7e16c944dcb875aee4264f7ce1` (SHA-256). The temporary resolver workflow is removed in the same candidate commit. Full locked CI remains the approval gate.

| Package | Previous | Resolved | Rationale |
|---|---|---|---|
| pin-project-lite | 0.2.17 | 0.2.19 | Yanked 0.2.17 and 0.2.18; upstream fixes parser and drop-guarantee checks |
| serde | 1.0.229 | 1.0.230 | Yanked version; update family together |
| serde_core | 1.0.229 | 1.0.230 | Same coordinated version |
| serde_derive | 1.0.229 | 1.0.230 | Same coordinated version |

Prior corrected cookie 0.18.4, serde_json 1.0.157 and url 2.5.9 preserved. No advisory ignored, severity policy weakened or version forced across incompatible constraints.

## Residual migration matrix — next patch or next release; Ubuntu port gate

Target evidence: locked inverse trees and filtered metadata for x86_64-pc-windows-msvc and x86_64-unknown-linux-gnu from the same resolver run, after the four patch updates. "Absent" means no resolved dependency path for that target/current feature set; this is not a universal assertion. Linux dependency presence does not prove runtime exploitability. Ubuntu build/test not performed, and no Linux distribution is authorized.

| Advisory / package | Current lock | Windows | Linux | Target migration / prerequisite | Risk and required validation | Disposition |
|---|---|---|---|---|---|---|
| RUSTSEC-2026-0543 chrono (unmaintained) | 0.4.45 | Absent | Absent | Remove optional declaration via maintained serde_with upstream; or Jiff 0.2.x / Time 0.3.x when upstream supports replacement; exact stable version TBD. serde_with 3.24.0 declares chrono ^0.4.20 optional; active features alloc, default, macros, std, no chrono | Medium if feature/configuration changes; verify timestamps, preference serialization, cache, serial protocol deadline/throughput and CPU/memory; no benefit to removing absent runtime feature | Track upstream; no current runtime migration |
| RUSTSEC-2024-0370 proc-macro-error (unmaintained) | 1.0.4 | Absent | Present (build macros: glib-macros/gtk3-macros) | Replace through supported GTK/WebKitGTK/Tauri upgrade; no patched release, alternatives manyhow/proc-macro2-diagnostics, target exact version TBD by upstream | High if forced; compiler macro compatibility, Linux build/packaging/regression | Track GTK migration; Ubuntu gate |
| RUSTSEC-2026-0371 zbus_names (unmaintained) | 4.3.5 | Absent | Present | Remove standalone crate; zbus >=6.0.0 names module via compatible tauri-plugin-opener (current 2.7.3 requires zbus ^5.9; target plugin version TBD) | Medium/high, breaking major/API; D-Bus identity, URL opener, permissions, Linux packaging | Blocked by resolver; Ubuntu gate |
| RUSTSEC-2026-0370 zvariant (unmaintained) | 5.15.1 | Absent | Present | Remove standalone crate; zbus >=6.0.0 wire module; coordinated opener upgrade | Medium/high; D-Bus serialization, ABI and desktop integration; avoid separate forced upgrade | Blocked by resolver; Ubuntu gate |
| RUSTSEC-2026-0372 zvariant_derive (unmaintained) | 5.15.1 | Absent | Present | Remove standalone crate; derive macros provided by zbus >=6.0.0; coordinated opener upgrade | Medium/high; compile/macro and D-Bus behavior regression | Blocked by resolver; Ubuntu gate |
| RUSTSEC-2024-0429 glib (unsound) | 0.18.5 | Absent | Present | glib >=0.20.0 or supported upstream backport that addresses advisory; current GTK 0.18.2 requires glib ^0.18 and WebKitGTK 2.0.2 belongs to old stack; compatible Tauri/GTK/WebKitGTK release version TBD | High if forced; native UI, WebKitGTK, accessibility, tray, packaging and performance; re-audit exact dependency and test on Ubuntu | Not a Windows release blocker by current target evidence; blocks Ubuntu release until remediated or explicitly assessed |

Dry-run evidence: Cargo rejected zbus 6.0.0 (tauri-plugin-opener 2.7.3 requires ^5.9), and glib 0.20.0 (gtk 0.18.2 requires ^0.18). Neither candidate was applied. Reassess on every dependency maintenance checkpoint and before a Linux candidate. Do not add direct dependencies or patch upstream solely to suppress lockfile notices. An intermediate patch is reasonable only once supported compatible upstream versions and regression evidence exist.

## Validation gates

- Run all six CI checks at the final candidate, confirm RustSec warnings and no new vulnerability errors, verify F1 lock versions, check the signed LocalTest MSIX smoke.
- No claim of physical serial performance or Ubuntu runtime compatibility from dependency resolution. Preserve existing one-shot serial worker, nominal deadline and measured release targets; benchmark CPU/memory, latency and unplug/reconnect on a physical board before release.
- Reconcile licenses and notices with the resolved packages in PP-186/PP-185; no new package added. Obtain owner acceptance of residual risks before version promotion.

References: https://github.com/taiki-e/pin-project-lite/blob/main/CHANGELOG.md ; https://github.com/serde-rs/serde/releases ; https://rustsec.org/advisories/RUSTSEC-2026-0543.html ; https://rustsec.org/advisories/RUSTSEC-2024-0370.html ; https://rustsec.org/advisories/RUSTSEC-2026-0370.html ; https://rustsec.org/advisories/RUSTSEC-2026-0371.html ; https://rustsec.org/advisories/RUSTSEC-2026-0372.html ; https://rustsec.org/advisories/RUSTSEC-2024-0429.html ; https://github.com/tauri-apps/tauri/issues/12048

## F3.13.1.A — 2026-12-27 follow-up (pending final CI)

CI #60 detected RUSTSEC-2026-0724, zbus 5.19.0 (patched >=6.9.0), in the
unchanged lockfile. The only parent is tauri-plugin-opener 2.7.3, whose
Linux/BSD target dependency requires zbus ^5.9. The plugin is registered but
no opener command, frontend import or functional call was found in main code
search or the feature PR diff. Remove the unused plugin and its frontend
package/capability rather than forcing an incompatible upgrade. The candidate
prunes 42 lock packages, including zbus, zbus_names, zvariant and
zvariant_derive, without changing any retained version or checksum. CI #61
reported lock reconciliation; Cargo diagnostic CI #62 removed the final
unused tracing-attributes feature/package. Reconstructed lock SHA-256 matches
Cargo's output: 77e62460f11a39d36d0f198bc2ce204559a1ca3d38e1b7113fc4ee304a182605.
Remove the temporary diagnostic step and retain the full locked CI gate.
The three unmaintained advisories associated with those removed packages are
expected to disappear (six warnings -> three); verify with full RustSec CI.
The original matrix above is historical; chrono, proc-macro-error and glib
remain tracked, with the GTK stack and actual Ubuntu build/runtime validation
still future gates. No advisory suppression or Linux release claim. The
locked Windows/Linux graph checks added to CI must confirm resolution and
absence of the removed chain; local Cargo offline validation was blocked by
missing exact serde 1.0.230. No schedule change.
