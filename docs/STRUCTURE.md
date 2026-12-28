# Repository structure

Generated dependencies, test captures, binaries and package staging are excluded from Git. This map covers source-controlled components.

| Path | Purpose |
| --- | --- |
| `AGENTS.md` | Engineering, accessibility, performance and validation rules. |
| `README.md` | Public overview and Windows local test build instructions. |
| `LICENSE` | GPL-3.0 license text. |
| `ACCESSIBILITY.md` | Accessibility target, keyboard usage, support and open validation gaps. |
| `docs/SECURITY_RISKS.md` | Residual security release-gate risk register. |
| `.gitignore` | Excludes local files, credentials, packages and build output. |
| `.github/copilot-instructions.md` | Repository guidance for Copilot contributions. |
| `.github/pull_request_template.md` | PR summary, validation, acceptance and resource impact prompts. |
| `.github/workflows/ci.yml` | Windows build and packaging, explicit CodeQL and dependency audits, and gated tag promotion. |
| `.vscode/extensions.json` | Recommended editor extensions. |
| `tests/accessibility.test.mjs` | Dependency-free locale, semantic markup and WCAG contrast-token checks. |
| `package.json`, `package-lock.json` | npm scripts, dependencies and pinned dependency tree. |
| `tsconfig.json`, `vite.config.ts` | TypeScript and multi-entry Vite build configuration. |
| `src/index.html`, `src/main.ts` | Island markup and interaction, snapshot and visibility logic. |
| `src/settings.html`, `src/settings.ts` | Settings navigation, hardware inventory, preferences and startup UI. |
| `src/styles/accessibility.css` | Optional palettes, readable typography, reduced motion and Windows forced colors. |
| `src/ui/accessibility.ts` | Shared preference application and cached metric readout. |
| `src/styles/tokens.css` | Shared colors, grid spacing and corner radius. |
| `src/styles/window.css`, `src/styles/settings.css` | Island and settings layouts and type. |
| `src/ui/metrics.ts` | Metric rows, segments and collapsed summary rendering. |
| `src/ui/configuration.ts` | TypeScript contracts for the settings commands and data. |
| `src/ui/i18n.ts`, `src/ui/locales.json` | Locale selection and the shared English, Portuguese, Spanish and German catalog. |
| `src/assets/fonts/` | Local Silkscreen Regular WOFF2 and its OFL notice. |
| `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` | Rust dependencies, locked versions and release profile. |
| `src-tauri/.gitignore` | Excludes Cargo output and generated Tauri schemas. |
| `src-tauri/build.rs`, `src-tauri/tauri.conf.json` | Tauri build entry, app metadata, island settings and bundle configuration. |
| `src-tauri/capabilities/default.json` | Tauri permissions for local app windows. |
| `src-tauri/src/main.rs`, `src-tauri/src/lib.rs` | Native entry point, setup, commands and orderly shutdown. |
| `src-tauri/src/commands.rs` | IPC between Rust and the two webviews. |
| `src-tauri/src/window.rs` | DPI-aware window geometry, centering, compositor modes and native context menus. |
| `src-tauri/src/z_order.rs` | Event-driven Win32 topmost recovery without taking keyboard focus. |
| `src-tauri/src/settings.rs`, `src-tauri/src/startup.rs` | Local diagnostics and preferences, Win32 registry startup and MSIX startup. |
| `src-tauri/src/cache/mod.rs`, `src-tauri/src/cache/sampler.rs` | Shared 60-sample cache, monotonic collection time, coherent frozen presentation, mode, visibility, cadence and deduplicated events. |
| `src-tauri/src/collectors/mod.rs` | Snapshot schema and orchestration of local collectors. |
| `src-tauri/src/collectors/cpu.rs`, `memory.rs`, `disk.rs` | Selective sysinfo refreshes, CPU baseline and storage volume classification. |
| `src-tauri/src/collectors/gpu.rs` | DXCore inventory, adapter selection, NVML and PDH readings. |
| `firmware/esp32/` | CIY1 verification responder, bounded UART adapter, native tests and isolated PlatformIO build-only firmware and candidate integrity tooling; separate from the Store package. |
| `protocol/v1/` | Shared serial wire protocol and synthetic interoperability fixtures. |
| `protocol/v1/TELEMETRY.md`, `telemetry-contract.mjs`, `telemetry.test.mjs`, `fixtures/telemetry-v1.jsonl` | Versioned telemetry extension specification, test-only executable reference, automated contracts and synthetic wire vectors; no production transport. |
| `src-tauri/src/external_display/telemetry.rs` | Transport-independent host telemetry engine, separate in-memory consent, bounded negotiation and paced cache-only wire frames; driven by the native telemetry worker. |
| `src-tauri/src/external_display/pairing.rs` | Local single-device pairing policy, revision-bound receipts, identity comparison and revocation. |
| `src-tauri/src/ai/` | Placeholder for a future local usage collector. |
| `src-tauri/examples/coletor_cli.rs` | Standalone sample and process resource diagnostic. |
| `src-tauri/icons/` | Master SVG and generated PNG, ICO and ICNS assets used by Tauri and MSIX. |
| `src-tauri/packaging/AppxManifest.xml` | MSIX identity template, supported Windows family, visual assets and opt-in startup task. |
| `src-tauri/packaging/build-msix.ps1` | Validates the x64 binary and stages the EXE, manifest, logos and license for MakeAppx. |
| `scripts/Start-LocalTest.ps1` | Standalone accessibility validation launcher with a separate user profile and blocked startup changes. |
| `src-tauri/packaging/test-msix.ps1` | Ephemeral hosted-runner signature, install, launch and removal probe; does not modify the distribution artifact. |
| `docs/DESIGN.md`, `docs/ROADMAP.md` | Visual specification, project history, measurements and future work. |
| `docs/RELEASING.md` | GitHub rules, release and public visibility procedure. |
| `docs/img/pixelpulse-banner.svg` | README artwork based on the original PixelPulse mark. |

sysinfo is MIT. window-vibrancy, nvml-wrapper and windows are available under MIT or Apache-2.0. The embedded font retains its separate OFL notice. Confirm licenses for newly introduced dependencies and preserve required notices.

### Firmware telemetry receiver (F3.13.3)

`firmware/esp32/include/pp_telemetry.hpp`: fixed-capacity protocol receiver and state. `pp_telemetry_adapter.hpp`: bounded UART polling, separate from Arduino entrypoint and verification-only adapter. `tests/telemetry_test.cpp`: portable receiver/adapter contracts. `ciy1-telemetry`: independent build-only target; no display driver initialization.

### Native host transport (F3.13.4)

`src-tauri/src/external_display/telemetry_worker.rs` drives a single consent-bound session, with bounded waits, revision/identity/epoch revocation and explicit lifecycle status. The native serial adapter owns one exclusive lease for verification and telemetry; Settings start/stop commands do not modify firmware or persist sharing consent.
