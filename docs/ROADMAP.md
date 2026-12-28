# PixelPulse roadmap

Plan revision 0.14 · Maintenance release 1.1.0.0

## Release decisions

- Target current, supported Windows 11 x64 editions with WebView2. Keep Tauri 2 and the vanilla TypeScript frontend.
- Use an opaque, rounded island by default. Keep Acrylic and RGBA as opt-in compositor diagnostics. Keep the island topmost through Windows events without taking input focus.
- Display CPU, RAM, GPU and the Windows system volume. Extra volumes are opt-in. Storage values represent occupied capacity. Prefer discrete graphics when identified and use NVML for an unambiguous NVIDIA match or Windows counters when available.
- Keep diagnostics local, startup opt-in, and preferences in the user profile. Ship English (US), Brazilian Portuguese and Spanish.
- Use GPL-3.0 and retain the Silkscreen OFL notice. Merge by pull request and validate the exact main revision before publishing. See the [release checklist](RELEASING.md).

## Progress

| Phase | Outcome |
| --- | --- |
| 0 | Cleaned the template, named the app, defined the release profile and organized the repository. |
| 1 | Built selective Rust collectors, optional NVML, a CLI and initial unit tests. |
| 2 | Added the snapshot cache, 60-sample history, atomic mode, sampler and Tauri event bridge. |
| 3 | Implemented native DPI-aware sizes, hover delays and pin/unpin behavior. |
| 4 | Added the art grid, font, palette, segmented bars and optional compositor material. |
| 5 | Implemented hidden-window suspension, display-aware event deduplication, selective GPU reads and DWM diagnostics. The Rust memory goal remains open. |
| 6 | Closed the visual design, added winning-metric labeling, event-driven topmost recovery, native exit and original icon. Local AI usage was deferred. |
| 7 | Added local inventory, discrete GPU discovery, extra volumes, locale selection and startup options. Validated diagnostics and preference changes on the GT 1030 test PC. Store certification, signed-package update/sign-in and broader GPU coverage remain open. |
| 8 | Prepared the 1.0.0 release branch and CI, moved island help text down 6 px, enlarged settings typography, and updated the public documentation. Repository visibility, merge, final release tag and Store submission are owner-operated steps. |

The English Microsoft Store submission procedure is retained in the [phase 7 documentation commit](https://github.com/renahangil/pixelpulse/blob/efafcf3717ebe576e87bbec87a8540cc1fc684fd/docs/MICROSOFT-STORE.md). Git history preserves earlier acceptance reports and release measurements.

## Release candidate validation

Windows x64 release build, Rust formatting, warning-free Clippy and all eight Rust tests passed. WebView2 verified footer spacing, settings typography in all three locales, native context-menu actions, and island resizing with an optional volume. MakeAppx built a 1.0.0.0 local-test package containing the same release executable and license. Signed installation and Store certification remain pending.

## Performance record

Use release builds and report the measurement duration, CPU normalization, counters and units. Targets are under 1% average CPU and under 25 MB resident private memory for the Rust process, and under 120 MB resident private memory including WebView2.

| Historical release measurement | Before optimization | After optimization |
| --- | ---: | ---: |
| Main process normalized average CPU | 0.041% | 0.008% |
| Whole group normalized average CPU | 0.088% | 0.064% |
| Main process resident private memory | 25.39 MB | 25.32 MB |
| Whole group resident private memory | 91.47 MB | 91.33 MB |
| Main process working set | 53.28 MB | 51.37 MB |
| Sum of working sets, including shared pages | 371.52 MB | 372.05 MB |

In the later 35.91-second diagnostics release run with settings closed, normalized average CPU was 0.005% for the main process and 0.065% for the group. Resident private memory was 25.51 MB and 95.75 MB respectively. The owner reported WebView readings of 62 collapsed and 68 expanded and PixelPulse readings of 24.2 and 24.4. The memory counter and units were unspecified. The main process exceeded the literal 25 MB target in controlled runs.

Keep Tauri for this release. If repeat release measurements with the same counter show the strict memory limit is still required, measure the CLI and NVML baseline before deciding whether to prototype Win32/Direct2D. Measure idle, collapsed and expanded on representative systems and verify behavior across monitors, DPI and drivers.

## Future work

- Validate AMD and Intel graphics, hybrid systems, linked adapters and sensor degradation. Confirm signed MSIX installation, update, uninstall and startup on a clean Windows VM. Recheck overlapped-window behavior with real apps and mixed DPI.
- Prototype Linux on Ubuntu 26.04 LTS, then check compatibility on Ubuntu 26.10. Reuse the frontend, cache and portable sysinfo collectors. Introduce platform implementations for mount discovery and labels, GPU telemetry, system inventory, preferences and XDG autostart. NVML is an option on supported NVIDIA Linux drivers; other adapters need Linux-specific accounting.
- Validate native window semantics on GNOME Wayland early. Wayland delegates placement and stacking to the compositor, so exact top-center and always-on-top behavior may require a supported compositor integration or a regular-window fallback. Test scale, pointer interaction and context menus. Build with WebKitGTK and validate a Linux package and CI on the supported baseline. [Ubuntu releases](https://wiki.ubuntu.com/Releases) · [Tauri Linux prerequisites](https://v2.tauri.app/start/prerequisites/#linux)
- Explore local AI usage counters for Claude Code and Codex. Read only token counts and timestamps. Keep prompt and reply content out of the feature.

## First release dependency review

GitHub Dependabot alert 1 (GHSA-wrw7-89jp-8q8g) flags glib 0.18.5 in the cross-platform Cargo lockfile. Tauri's Linux GTK/WebKitGTK dependencies require the glib 0.18 series. The upstream fix starts at 0.20, which is incompatible with those constraints. Cargo's resolved dependency tree for x86_64-pc-windows-msvc contains no glib. The Windows release uses WebView2.

Review this advisory before enabling Linux builds or release targets. Linux support requires resolving the affected dependency through a supported upstream stack. The npm audit reported zero known vulnerabilities at the time of the review. [GitHub advisory](https://github.com/advisories/GHSA-wrw7-89jp-8q8g) ? [Tauri upstream issue](https://github.com/tauri-apps/tauri/issues/12048)

## Version history

| Plan revision | Date | Record |
| --- | --- | --- |
| 0.14 | 2026-11-22 | Improved integrated GPU activity collection, added the iGPU label and Version settings, and recorded Intel UHD validation. Adapter-wide memory readings remain future work. |
| 0.13 | 2026-11-21 | Prepared the 1.0.0.0 tag from verified main commits, the Microsoft Store listing link, the dependency review, and the GitHub release checklist. Store submission remains a separate step. |
| 0.12 | 2026-11-20 | Release candidate 1.0.0, Windows CI, documentation in English, release checklist and final settings typography. |
| 0.11 | 2026-11-20 | Diagnostics, startup, volumes, GPU fallback, locales and MSIX preparation. |
| 0.10 | 2026-11-20 | Opaque island, metric identification, z-order, exit and icon. |
| 0.9 | 2026-11-15 | Optimization audit and implementation, compositor trade-offs and owner measurements. |
| 0.8 | 2026-11-15 | Pixel-art graphics, font, optional Acrylic and reduced motion. |
| 0.7 | 2026-11-15 | DPI-aware island, hover and pin interaction. |
| 0.6 | 2026-11-15 | Cache, scheduler and Tauri events. |
| 0.5 | 2026-11-15 | Rust hardware collectors and sample CLI. |
| 0.4 | 2026-11-15 | Template cleanup, folders and release profile. |
| 0.3 | 2026-11-15 | GPL-3.0 adopted. |
| 0.2 | 2026-11-15 | Project name, pixel-art direction and GitHub workflow. |
| 0.1 | 2026-11-15 | Initial project plan. |

## 1.1.0 validation and follow-up

On an Intel UHD laptop, the diagnostic CLI from 9f64ffe returned 29 valid activity
samples after the initial sample, ranging from 5% to 53%. The owner confirmed
that the expanded island rose during video playback and dropped after closing
the browser tab. The Intel test confirms activity collection with this build.
The exact failure mechanism in 1.0.0 remains unconfirmed.

An earlier diagnostic session saw a Windows counter registration error while only
the Microsoft Basic Render Driver was available. That error did not recur on Intel UHD.
AMD integrated, NVIDIA discrete and hybrid hardware validation, a signed MSIX
update with preference persistence, and release performance measurements remain
pending. Check resume and restart as part of that validation.

Plan adapter-wide dedicated and shared graphics memory readings in Diagnostics for
1.2.0, subject to validation on Intel UHD and NVIDIA GT 1030. Version 1.1.0 measures
GPU activity. Set PIXELPULSE_RELEASE_DATE to the chosen release date (YYYY-MM-DD)
before building distribution binaries to display the date on the Version screen.

## 1.2.0.0 security checkpoint (F1.1)

- The dependency remediation candidate updates cookie from 0.18.2 to 0.18.4 (RustSec RUSTSEC-2026-0594; patched from 0.18.3). Keep the dependency graph locked and avoid unrelated runtime changes.
- The prior Windows CI passed nine Rust tests, frontend build, lint, release build and unsigned LocalTest packaging. The default CodeQL check was neutral for the lockfile-only PR, so F1.1 introduces explicit scans for Actions, JavaScript/TypeScript and Rust, RustSec and npm audits, a Windows-target dependency tree/license record, and a signed LocalTest install/launch/remove probe on an ephemeral hosted Windows runner. No release signing credential is used.
- These are planned validation gates, not successful test claims. Record the results for the exact candidate. An unavailable AppX/interactive desktop on the runner must be reported, not treated as a successful smoke test. Confirm the Dependabot alert on main only after owner-approved merge. Do not relax the existing ruleset, merge, promote a release, or begin F2 before the owner accepts the evidence.
- Store remains the only binary distribution channel. At the final authorized release, create the version tag and metadata-only GitHub Release without binary assets.

## F1.2 dependency remediation (owner approved)

The F1.1 independent RustSec audit loaded 1,691 advisories and detected four additional vulnerabilities already present in the main lockfile: serde_json 1.0.154 (RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659) and url 2.5.8 (RUSTSEC-2026-0592). Cargo produced the targeted updates to serde_json 1.0.157 and url 2.5.9, resolving form_urlencoded 1.2.3 transitively. The generated lockfile SHA-256 was verified before applying the exact diff. Re-run the complete CI and record the remaining RustSec informational warnings separately. Do not suppress advisories or infer successful remediation from version numbers alone. No merge or F2 work until the owner approves consolidated evidence.


## F1 merge and F2 accessibility candidate — 2026-12-24

- Owner approved F1.1/F1.2; PR #4 merged into protected main at `485bf64a83873625353e922a8c7cf1a7c19e2e95`. Post-merge run: https://github.com/renahangil/pixelpulse/actions/runs/51661507890. See [risk register](SECURITY_RISKS.md) for release gates.
- F2 implements opt-in palettes, system font, larger text, reduced motion and opt-in on-demand announcements. Keyboard and screen-reader semantics are always available. The taskbar entry provides an explicit keyboard route without stealing startup focus; this is a usability change. The Settings readout uses existing cached data and introduces no background polling. German catalog added in alphabetical native-name order; native-speaker and scaling review remain required.
- See [accessibility statement](../ACCESSIBILITY.md). Automated and manual validation must be distinguished; no claim of WCAG conformance or screen-reader certification. F3 remains blocked until owner approval; no release or version promotion.

### F2 — Palette selector visual previews (2026-12-24)

- Previous F2 candidate `bf503b14bba200000ac81d873f6b18f3adcd01d4` passed all six CI jobs (11 Rust tests and five accessibility contract tests passed; isolated signed LocalTest MSIX smoke passed). https://github.com/renahangil/pixelpulse/actions/runs/51662880088
- Owner requested previews in the palette dropdown. Use progressive enhancement of the native select, with decorative background/text/CPU/RAM/GPU/SSD swatches derived from shared theme tokens, visible native names and checked-state indication. Unsupported runtimes retain text options plus a separate visual sample list. Windows forced-colors uses the native system appearance. No new runtime dependency. Re-run CI and verify rendered options, selection, keyboard, assistive technology and layout in real WebView2 before F2 approval.
- Reference: https://developer.chrome.com/blog/a-customizable-select and https://developer.chrome.com/docs/modern-web-guidance/guides/forms/rich-media-picker .

## Accessibility expansion — next release

See the [WCAG 2.2 AA / WCAG2ICT engineering matrix](accessibility/WCAG-2.2-AA-MATRIX.md). Release 1.2.0.0 adds Pause/Resume only; deeper remediation and human audit are deferred. Existing F2 accessibility remains in scope and no full conformance is claimed.


## Dependency maintenance — next patch / next release (F3.7.1)

See the [dependency migration matrix and target evidence](architecture/DEPENDENCY-REMEDIATION-F3.7.1.md). The four approved yanked packages are updated in the candidate, subject to the full locked CI. The six remaining warnings have no active Windows dependency path under the current features; five have active Linux paths, while chrono is optional and absent from both examined targets. Track upstream serde_with, Tauri opener (ZBus 6 migration), and GTK/WebKitGTK (GLib >=0.20 or supported fix and proc-macro-error replacement). Do not force incompatible upgrades. Treat these Linux issues as an explicit Ubuntu release gate and consider a maintenance patch once supported versions and regression evidence are available. No schedule shift or Linux release commitment.

## External Displays — F3.8 reference responder

Add a separate, dependency-free CIY1 firmware verification core and bounded
UART loop adapter, preserving the one-shot consent and fail-closed Windows
host flow. Native tests cover canonical protocol interoperability, malformed
frames, size bounds, recovery, declared capabilities and UART backpressure.
No serial port is opened by these tests, no device is flashed, no settings or
Windows runtime are changed, and nothing from this prototype enters the MSIX.
Physical board integration, actual capabilities, stable identity provisioning,
USB reconnect, resource/latency measurement and display output remain gates.
The V0.17 planned dates are unchanged; F3.8 is an incremental engineering
checkpoint, not release approval. See [firmware README](../firmware/esp32/README.md).

## External Displays — F3.9 build-only CIY1 integration

Integrate the verification responder with the validated ESP32-S3 CIY1
UART0 configuration, pinned PlatformIO platform and minimal local board
profile. The verification-only image intentionally omits LCD, touch,
brightness, relays, networking and metric streaming; both capabilities
remain false. A domain-separated SHA-256 label derived locally from the
factory MAC is stable but not authentication; no raw MAC is transmitted.
Build and measure static firmware RAM/flash estimates; actual resource use
and host-serial behavior remain physical gates. Keep generated binaries out
of Git and the Store package. No flash/write, erase, release promotion or
next phase without owner approval; preserve original V0.17 dates.

## External Displays — F3.10 candidate and recovery preparation

Owner approved F3.9 / CI #50: ESP32-S3 verification build succeeded in
38.26 s, with 19,776 / 327,680 bytes static RAM (6.0%) and 265,873 /
6,553,600 bytes application Flash (4.1%). These are build estimates,
not dynamic measurements. Add temporary PR firmware artifact retention
with SHA-256, exact source/checkout/run metadata and offline integrity
tests. The artifact is not a release or approval to flash. See
[preparation gate](architecture/EXTERNAL-DISPLAYS-F3.10.md). Keep the
approved schedule and require a verified recovery route before any
physical write. Preserve prior local builds separately from real
readback backups, which may contain private data.

## External Displays — F3.10 physical validation and F3.11 port label

Owner accepted the F3.10 physical gate on 2026-12-26. CI #51 candidate
was installed only in the authorized app0 range on the CIY1 reference
device; two complete, independently read, matching 16 MiB backups and
an off-device copy were verified beforehand. Post-write verification
matched all four checked regions. PP1 request/reply succeeded with a
single observed 33.77 ms round trip; native verification, one-shot
consent, port release and automatic hot-plug succeeded. Rollback has
not been physically tested. Verification image still does not initialize
LCD, touch or brightness, or stream metrics.

Four local 60 s process-tree samples (120 total) yielded average CPU
0.120% disconnected, 0.107% connected idle, 0.924% during five manual
checks, and 0.107% afterwards; private committed memory averages were
218.581, 218.829, 241.833 and 227.391 MiB respectively. These are one
machine's short observations, not continuous streaming, private
resident-set or main-process-only release-target measurements. Working
set sums can double count shared pages; longer resource tests remain
a release gate.

F3.11: the Windows PnP friendly name reported CH340 (COM3), but the
interface-property lookup left the candidate label unavailable.
Prefer a valid interface PortName; otherwise locate the exact present
device instance and read its existing hardware key's PortName using
query-only access, bounded REG_SZ and strict COM label validation.
Never use the label for identity, transport, pairing or consent;
missing or malformed values remain unknown. No new dependencies,
polling, serial operations, firmware or UI changes. Windows module
harness: four tests passed, including precedence, invalid/missing and
bounded registry value cases; fmt and clippy passed. Full CI and
physical label/hot-plug regression remain pending for the exact
candidate. Preserve V0.17 dates and the existing feature branch;
no merge or release without owner approval.

## External Displays — F3.11.A consent guidance

Owner approved F3.11 after CI #53 and the physical COM3 label, verification,
hot-plug and port-release retest (ten reported acceptance criteria).
The focusable verification button remains semantically unavailable until a
current candidate and fresh explicit one-shot consent are present. Visible
localized guidance explains selection, authorization, readiness and busy
states without replacing the verification result. No serial, firmware or
dependency change. CI and physical UI retest remain the acceptance gates.

Next proposed checkpoint (F3.12, subject to owner approval): durable
per-device pairing within PP-171 (original planned 2027-01-11 through
2027-01-15). V0.17 already specifies Always use / Use once / Not now.
Store only minimal local identity and approved policy, never COM number as
identity, raw serial secrets or a reusable one-shot verification token.
Revalidate identity/protocol and fail closed on mismatch; support forgetting
a device and handling offline/reconnected devices. The self-reported
firmware identifier is not cryptographic authentication. Persisted approval
does not authorize firmware writes or metric sharing. Validate restart,
changed COM, rejected/unrecognized device and revoked approval before
streaming or activation. Original dates remain unchanged.

## External Displays — F3.12 pairing policy

F3.11.A accepted on 2026-12-27: CI #58 passed all six jobs (20 frontend
contracts, 45 Rust tests). Owner confirmed ten practical criteria on COM3,
four locales, hot-plug and released port using pyserial. F3.12 adds one
local pairing policy: Always use persists a bounded protocol identity and
local OS interface locator in the isolated settings profile; Use once is
session-only, and Not now dismisses the receipt without hiding the candidate.
Forget device revokes the policy. Revalidation is event-driven, one attempt
for the remembered locator only, with no idle polling, metrics, display
activation, or firmware write. COM is a label, not identity. A changed
interface path must be manually verified and paired; firmware metadata and
device ID are self-reported, not cryptographic authentication. A mismatch
remains unverified. Original PP-171 dates unchanged. One physical reference
device: test app restart, hot-plug, rescan, revocation, then one OS restart;
different identity and changed COM simulated. Pending full CI and physical
retest. No claim of arbitrary hardware compatibility.

## External Displays — F3.13.1 telemetry contract

Owner accepted F3.12 on 2026-12-27: CI #59 passed all six checks;
12 practical criteria confirmed on the sole CIY1 reference device, including
Always use across Windows restart, Use once, Not now/Rescan, Forget device,
locales and COM3 release. Different physical hardware remains untested.

F3.13.1 defines [PP1 telemetry extension v1](../protocol/v1/TELEMETRY.md):
separate explicit metric-sharing authorization beyond pairing, correlated
readiness negotiation, four cache-only percentage readings (CPU/RAM/GPU/disk),
nullable fixed-point values, bounded messages, sequence, pause/stale states
and expiration. No runtime, UI, firmware, new dependency, actual metrics or
serial operations. Nine local Node test groups passed (six synthetic vectors,
invalid framing/version/ranges, consent, expiry, sequence, maximum sample 249
bytes with LF). The six existing CI jobs remain the integration gate; physical
streaming and resource validation are future gates, not measured here.

PP-174 is in execution for contract and later firmware work; PP-172 and PP-167
remain in progress. Preserve the original V0.17 schedule and planned dates.
F3.13.2 requires owner approval after F3.13.1; implement coherent cache
measurement age and pause metadata, bounded host sender and separate consent
without a second collector. Target firmware and display rendering need their
own validation and approval; no firmware write, merge or release authorized.

## F3.13.1.A — Remove unused opener dependency

CI #60 passed Windows (21 accessibility, 9 telemetry, 49 Rust), CodeQL
and npm; full RustSec audit failed on RUSTSEC-2026-0724 (zbus 5.19.0,
fixed >=6.9.0). Cargo.lock was unchanged by the telemetry contract.
Owner approved scoped remediation on 2026-12-27. Default-branch search and
feature PR diff review found no functional use of the opener plugin;
remove its Rust and npm declarations, registration and capability permission.
No forced major update, no added dependency or advisory exemption.
The lockfile candidate prunes 42 packages (474 -> 432), preserving versions/checksums of retained
packages; CI #61 exposed a lock reconciliation requirement. Diagnostic CI #62
resolved one further unused tracing-attributes feature/package. The reconstructed
lockfile SHA-256 exactly matches Cargo's output:
77e62460f11a39d36d0f198bc2ce204559a1ca3d38e1b7113fc4ee304a182605.
The temporary diagnostic step is removed; all normal locked gates remain. npm lock removes the plugin only.
Local Cargo offline resolution could not access the exact locked serde
version; final CI must validate --locked graphs on Windows and Linux, Windows
build/tests, firmware build-only and the unmodified full RustSec audit.
Ubuntu runtime support remains a separately gated future port; removal of
this unused plugin does not implement it. Preserve V0.17 planned dates.
After authorized 1.2.0.0 release, archive the final single-collector/cache
architecture and editable diagram, with actual release tag, platform/serial
flows, performance and limitations, as project knowledge. F3.13.2 remains
blocked until all six checks and owner approval.

## F3.13.2 — Host telemetry engine and timestamped cache

Owner accepted F3.13.1 / F3.13.1.A and the three residual RustSec warnings
on 2026-12-27: CI #63 success (six checks, 21 accessibility, 9 Node telemetry
contracts, 49 Rust tests; 432 dependencies, three allowed warnings and no
blocking vulnerability). Preserve the original V0.17 schedule.

Retain monotonic collection-start time alongside the cache snapshot, with
pause state and frozen sample under the existing lock. Read only the four
approved percentages; never request extra sensor sampling or change hidden
sampling suspension. Host-side Rust telemetry engine uses separate single-use
in-memory consent bound to paired locator/record and discovery revision,
fresh hello correlation and matching identity, canonical telemetry_ready,
bounded RX and I/O deadlines, latest-only cadence (2/5 s), saturating age,
nullable values, sequence and close-on-error/stop. Shared six wire vectors
match Rust byte-for-byte. Isolated harness: 30 tests passed (10 added, including
cache coherence); lint passed with harness-only dead-code allowance because
Tauri discovery and sampler are not linked there. Full locked CI is required.

The engine is transport-independent, not wired to a production serial worker
or exposed by IPC/Settings in this phase. No additional native port opening,
no actual metric transmission, no display activation, no firmware change.
Physical telemetry, native exclusive-worker integration, revocation/hot-plug
coordination, localized consent UI, receiver and display rendering require
subsequent approved gates. No performance or Ubuntu runtime claim; preserve
existing verified-only behavior. F3.13.3 not started.

### F3.13.3 — receiver build-only gate

F3.13.2 approved (CI #64, 6 checks). Implement isolated PP1 receiver and bounded UART adapter; build both CIY1 targets and compare static RAM/Flash, preserve firmware verification flow. Acceptance: portable tests, six CI checks, candidate integrity and physical flash gate separately approved. No LCD activation, no native host worker integration, no firmware write. Original schedule unchanged.

### F3.13.4 — native transport integration

F3.13.3 physically validated and owner approved (CI #65, six checks; 82/82 preparation and physical criteria). The native worker shares one exclusive serial lease with verification, starts only after independent Settings consent and a current paired 0.2.0-telemetry receiver, and reads the existing cache at 2/5-second cadence. Stop, rescan, change/forget pairing, hot-plug and shutdown revoke the session. No automatic metric-sharing reconnect, no firmware write or LCD activation. New explicit consent is required after revalidation. Validate CI, physical port release and actual host performance before advancing. Original schedule unchanged; preserve the three accepted RustSec warnings.

In-flight driver writes may finish before revocation takes effect; the receiver's expiry is the fallback when stop cannot be delivered. No dynamic Windows resource figures claimed until physical measurement.


### F3.13.4 owner acceptance and F3.13.5 — MAIN build-only (2026-12-27)

Owner accepted all 12 practical test groups and the consolidated F3.13.4
report. CI #67 passed six jobs; 100 automated test cases and 196 firmware
assertions were recorded, and the three previously accepted RustSec warnings
remain. Windows LocalTest / sole CIY1 device, 120 process-tree samples over
240.089 s: baseline/passive/active/recovery CPU 0.046/0.075/0.029/0.049%;
working set 448.958/449.378/449.184/449.096 MiB; private committed memory
248.357/248.043/245.537/251.420 MiB. Eight processes at each observation.
The transient COM3 access-denied during locale validation resolved on retry
and three subsequent opens; root cause unconfirmed. Results are short
single-machine observations, not resident-private release targets or a leak
certification. CSV evidence was recalculated from the supplied transcript.
No physical LCD rendering yet.

F3.13.5 approved for build-only on existing feature branch. Add separate
CIY1 MAIN LCD target, portable view model and LVGL adapter, explicit status
for stale/paused/unavailable/idle, bounded latest snapshot and refresh
cadence. Host accepts only exact telemetry receiver or MAIN candidate
version; still requires fresh verification/pairing on version changes and
separate session consent. Do not claim the actual display output based on
host sending frames. No touch/brightness command, rotation, other pages,
network, firmware write, merge, release or schedule change. Pinned display
dependencies and source profile documented in firmware README. Full six CI
checks and exact RAM/Flash/artifact evidence are pending. Physical LCD,
timing, PSRAM/headroom, board electrical validation and rollback are separate
approval gates. PP-167/172/174 remain In Progress, original dates unchanged.

### F3.13.5 acceptance and F3.13.5.A — warning qualification (2026-12-27)

Owner accepted CI #68 build-only evidence (six checks, 61 Rust tests,
45 verification and 159 receiver assertions). MAIN static RAM 87,052 /
327,680 B (26.6%), app Flash 587,377 / 6,553,600 B (9.0%). Four RustSec
warnings: chrono, proc-macro-error, glib, field-offset (new yanked release);
one third-party const warning and four separate auditor installer yanks.
Owner authorized investigation and proportionate fixes, not physical upload.

Registry index and field-offset upstream 0.3.8 release confirm a non-yanked
compatible semver candidate for GTK's ^0.3 requirement; update only its
lock record, retaining rustc_version for other dependents. Upstream includes
alignment, lifetime invariance and pointer provenance fixes. No forced GTK
or Tauri migration. CI will check both locked graphs and compile GTK on
Ubuntu, in addition to all existing Windows gates. chrono advisory has no
patched version, serde_with still lists it as optional even in 3.25.0;
GTK 0.18 transitively selects glib 0.18 and proc-macro-error through its
macros; coordinated GTK stack upgrade is out of scope absent separate
approval and actual Ubuntu port validation. Do not suppress advisories.

Keep pinned smartdisplay 2.1.1 and LVGL, patch only its log tag to
const char* after explicit package install; check version and exact
declaration, fail on unexpected source, no warning suppression.
Build RustSec 0.23.0 from verified crate archive and original lock digest
with only four exact non-yanked dependency lock updates (serde trio 1.0.230,
pin-project-lite 0.2.19); no broad update or ignore. Local patch/idempotence
and four-record lock comparison passed; CI compilation/audit pending.
No firmware write, no merge/release, no runtime Ubuntu compatibility claim.
Original branch, milestone schedule and Jira PP-167/172/174 retained.


### F3.13.5.A — MAIN physical acceptance checkpoint (2026-12-28)

Owner approved CI #69 build-only (six checks) and the three residual
RustSec warnings; the candidate source is
`bedaf270fd3b75c57c89a6043a5b7ece15b41468`, PR #6,
[CI run 52173727386](https://github.com/renahangil/pixelpulse/actions/runs/52173727386).
The CIY1 MAIN static RAM estimate is 87,052/327,680 B (26.6%), and
application Flash estimate 587,377/6,553,600 B (9.0%); binary length
587,744 B. Warnings in the investigated categories fell from 9 to 3
(RustSec 4 to 3, smartdisplay 1 to 0, auditor installation 4 to 0).
The remaining chrono, proc-macro-error and glib advisories are not
suppressed. Locked Windows/Linux dependency graphs and Ubuntu GTK
compilation passed; full Ubuntu runtime is not validated.

The owner authorized one physical write of MAIN 0.3.0-main on the sole
ESP32-4848S040C-CIY1 reference board (ESP32-S3 rev. 0.2, 16 MiB Flash,
CH340/COM3), limited to app0 sectors 0x010000–0x09FFFF. Preparation
verified the original full backup, partition layout and OTA selection,
security information and two identical 589,824 B readbacks of the exact
write region. The CI #69 candidate was written and independently verified;
bootloader, partition table and OTA data matched their references.
Candidate SHA-256:
`e693ffee1abf7e65075cbd5d44581ab4cb3c14af3834bf5a3c39d734d4a6458e`.
Both rollback images SHA-256:
`ef6e31d61b5aa5d4b4e7742f0b5526e999be9727feb94a9d8c36bf5e38106f01`.
Rollback restoration itself has not been exercised.

Physical test groups 01–12 completed with owner-confirmed acceptance
criteria, including boot, PP1 handshake, synthetic controlled rendering,
live Windows telemetry, session and port ownership, stop/recovery,
resource sampling and final regression. Test 12: owner confirmed 10/10;
PowerShell reports matching local candidate and both rollback sizes/hashes,
four independent flash digests (bootloader 15,104 B at 0x000000,
partitions 3,072 B at 0x008000, OTA data 8,192 B at 0x00E000,
MAIN 587,744 B at 0x010000), no running PixelPulse at verification,
and successful COM3 reopen and close. LCD photograph shows all four
metrics N/A and NO ACTIVE SESSION. Verification is limited to those
regions, not proof of byte-for-byte equality of the entire Flash.
No additional physical write took place in Test 12.

Test 11: six complete summaries and 300 samples verified against local
CSVs; an interrupted recovery (25 samples) was retained but excluded.
New same-root-PID Active/Recovery runs each had 30 samples over 60.027/60.013 s:
normalized process-tree CPU 0.182/0.211%, peak two-second CPU 0.488/1.062%,
working-set averages 457.741/458.629 MiB, private committed averages
224.766/227.008 MiB and final private 222.059/222.629 MiB. Eight processes
in each; one secondary-process composition change during Recovery.
The prior five-minute Active run averaged 0.126% CPU. These short
single-machine observations show no sustained memory growth in the
observed recovery, but do not prove leak absence or compliance with
resident-private release targets. Dynamic ESP32 heap/PSRAM was not measured.

The 20.53 s owner video shows a visible roughly 1 s desktop-to-LCD
defasage in two CPU transitions (desktop change near 4 and 6 s, LCD
near 5 and 7 s; inspected at 0.5 s intervals). This is an observational
estimate, not instrumented end-to-end latency. The video also confirms
decimal/whole-percent presentation differences, non-pixel metric values,
generic disk label instead of system-volume label, and absent desktop icons.
Current 2/5 s cache/transmit scheduling is a hypothesis to instrument;
the LCD's refresh loop alone does not establish the cause.

**Decision:** GO for functional closure of CI #69 MAIN reference baseline;
NO-GO for final firmware/release promotion until refinement and subsequent
acceptance. PP-167, PP-172 and PP-174 remain In Progress: broader features
are not complete. No changes to original V0.17 planned dates, existing
feature branch or PR.

### F3.13.5.B — proposed MAIN parity refinements (owner approval pending)

- REF-01: Canonical whole-percent presentation for the same snapshot on both
  surfaces, preserve internal precision and null semantics; test boundary
  values and avoid double rounding of fixed-point transport.
- REF-02: Instrument cache acquisition, host dispatch, serial receipt and
  LCD presentation using correlated sequence/age; send latest cached data on
  new snapshot when authorized, with bounded cadence, no extra hardware
  collector or busy loop. Evaluate a 1 s transport cap only if useful;
  retain 2/5 s sampling policies unless separately approved. Proposed
  target: P95 visible update skew <= 500 ms across at least 30 controlled
  matched transitions, with no lost/queued stale frames or increased
  sampling; validate CPU/memory under comparable conditions.
- REF-03: Reuse the existing licensed pixel typography (Silkscreen/OFL)
  when suitable, or approve a legible compatible bitmap subset; verify
  values 0–100%, N/A, contrast, layout and native 480x480 rendering.
- REF-04: Match desktop dynamic GPU/iGPU and system-volume naming, use
  explicit bounded display metadata only if necessary, with negotiated
  compatibility, safe fallback and no raw hardware identifiers. Do not
  hard-code Windows drive letters or change telemetry consent.
- REF-05: Evaluate reusing original desktop CPU/RAM/GPU/storage pixel
  icons as local LVGL-compatible assets; preserve original design/license,
  compare RAM/Flash and legibility, no external downloads or runtime assets.

Implementation order: establish instrumented baseline; canonical values
and cache dispatch; typography/labels/icons; portable tests and all six CI
checks, static RAM/Flash and warning review; present exact new candidate
and compatible rollback plan for owner approval before any physical write.
Then repeat targeted physical validation including pause/stale/stop,
hot-plug, consent/port release, visual parity and synchronized performance.
No change to wider MAIN/HW/AI/LOG, touch, brightness, rotation, provision,
Ubuntu or release scope. Original milestone dates unchanged; implementation,
new firmware write, merge and release are not authorized by this proposal.


### F3.13.5.B — owner-approved build-only implementation (2026-12-28)

Approved scope: REF-01 through REF-05, existing feat/external-displays and PR #6,
original dates unchanged, no hardware write or release. CI #69 MAIN 0.3.0-main
remains the physical baseline. Candidate MAIN 0.3.1-main negotiates telemetry
v2 only after exact identity revalidation and explicit session consent; legacy
telemetry v1 remains available. Whole integers derive from the original cached
values, preserving null; bounded GPU kind and drive-letter metadata carry no
raw device identifier or path. Consent descriptions updated in EN/PT/ES/DE.
V2 checks cache publication at a bounded 250 ms cadence, with 2/5 s heartbeat;
no additional hardware collector. LCD uses 16 segments, existing UNSCII pixel
glyphs scaled 2x for values and rasterized original desktop icon masks.
Portable C++ checks passed (45 verification, 178 telemetry, MAIN model).
Pending: complete CI six checks, final static RAM/Flash/warnings, hardware
visual/latency validation and exact new write-region/rollback approval.
Sequence and age correlate snapshots but do not establish visible latency.
No firmware write, merge or release authorized; no schedule/status transition.


### F3.13.5.B — build-only acceptance evidence, CI #72 (2026-12-28)

- Source candidate `274c8da57796b6c6e24ad618c2f36074e79f1d5b`, PR #6,
  [CI #72 / run 52271274061](https://github.com/renahangil/pixelpulse/actions/runs/52271274061),
  attempt 1, checkout `53a9b072c2c560c494b8543f40266167a231f9c0`.
  All six jobs completed successfully: Windows checks, npm dependency audit,
  CodeQL Actions/JavaScript-TypeScript/Rust, Rust dependency audit (Ubuntu).
  CI #71 failed at cargo fmt; formatting-only follow-up is included in #72.
- Windows: 63 Rust tests passed, zero failed; accessibility/telemetry
  contracts, Chromium checks, lint, LocalTest launcher, release build,
  packaging and signed MSIX smoke probe passed. npm audit reported zero
  vulnerabilities. Ubuntu locked dependency graphs and GTK check passed;
  no Ubuntu runtime certification.
- ESP32: 45 verification and 178 telemetry assertions, MAIN model and
  artifact integrity tooling passed. All three firmware profiles built
  without upload. Static RAM/Flash (bytes): VERIFY 19,776/265,897;
  TELEMETRY 19,856/267,853; MAIN 87,052/550,969 (26.6% of 327,680;
  8.4% of 6,553,600). Versus CI #69 MAIN, static RAM unchanged,
  Flash reduced 36,408 B (6.20%). Dynamic heap/PSRAM not measured.
- RustSec reported exactly three previously accepted warnings:
  chrono 0.4.45 (RUSTSEC-2026-0543, unmaintained),
  proc-macro-error 1.0.4 (RUSTSEC-2024-0370, unmaintained),
  glib 0.18.5 (RUSTSEC-2024-0429, unsound).
  No new warnings in the tracked categories; Windows smoke probe reports
  zero warnings. No advisory suppression changes.
- Downloaded artifacts independently verified against CI ZIP digest and
  ZIP CRC; MAIN manifest SHA-256 entries and image lengths verified.
  MAIN artifact ID 18039404102, 376,432 B,
  SHA-256 `3d81b4e63451b0e6562506da787443119b239468ef0e1f55a694d135359ab930`.
  MAIN firmware.bin 551,328 B, SHA-256
  `75525b1b5e484637937b29375c791ba7d7232de32447bd3fe51b58a09b13af02`.
  Bootloader and partition images match CI #69 hashes and file sizes.
  Windows artifact ID 18041285906, 3,435,680 B, SHA-256
  `a3f3633d07f0212ce7a50b11d208c083ff1eaa8e00250f03ff88f0fd942830f1`.
  Artifacts expire 2027-01-11 according to CI metadata.
- Proposed next gate: read-only physical preparation for MAIN 0.3.1-main.
  Reconfirm current CI #69 firmware and OTA selection, security info,
  bootloader/partitions and retained Telemetry backups; create and verify
  two independent current MAIN rollback readbacks before any write.
  Candidate app0 image range 0x010000–0x09699F; sector extent
  0x010000–0x096FFF (552,960 B), within the previously tested
  0x010000–0x09FFFF region. Back up the full previous region (589,824 B)
  including the older MAIN tail, preserving pre-existing backups.
  New flash authorization is required. Plan subsequent readback,
  cold boot, v1/v2 negotiation, consent, visual parity and at least
  30 matched latency transitions (target P95 <= 500 ms), pause/stop,
  reconnect and performance regression checks. Instrumentation of visible
  end-to-end latency and physical legibility remain pending; UNSCII
  bitmap typography is not identical to Silkscreen.
- Decision: build-only GO for candidate review; physical flash and release
  NO-GO without owner approval. CI #69 remains installed. No branch,
  milestone dates, Jira parent-card statuses, merge or release changes.
