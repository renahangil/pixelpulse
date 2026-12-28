# Adaptive MAIN v0.1 — CI72 build-only branch

Owner-approved design and build-only validation, 2026-12-28. Base: CI #72 source commit `274c8da57796b6c6e24ad618c2f36074e79f1d5b`; existing PR #6 remains untouched. The branch is a non-merge build sandbox, not a release candidate or device provisioning authorization.

- Adaptive MAIN rendering for hardware-only, one or two consented AI providers. Fixed objects, 16-segment bars, existing hardware colors, coral AI accent. Menu strip is visual only until touch qualification.
- AI presentation and Rust quota core are isolated, not wired to provider accounts, live Tauri state or serial telemetry. PP1 v1 is unchanged. No credentials, API usage, network calls in the new core, or new dependencies.
- Local portable C++ MAIN model and layout suites passed with warnings as errors. 13 island presentation tests and 18 Rust quota core tests passed. Actual firmware compilation, LCD readability, latency and performance remain unverified until the isolated CI and subsequent authorized physical tests.
- Pin PlatformIO 6.2.0, Espressif32 6.9.0, esp32_smartdisplay 2.1.1 and LVGL 9.5.0. Build only; a temporary artifact with SHA-256 manifest is evidence, not permission to flash. No release, merge, signing, or device access.
- Qualification remaining: CI72 Test 09–12; benchmark the candidate 0/1/2 providers with comparable 30-minute windows and real LCD measurements, then integration and versioned AI transport review. Preserve CI72 artifacts and the original feature branch.
