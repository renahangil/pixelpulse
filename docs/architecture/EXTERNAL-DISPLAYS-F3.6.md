# F3.6 — Passive External Displays Settings

Jira PP-167 / PP-170 / PP-171 / PP-172. Owner accepted F3.5 / CI #44. Original dates remain unchanged.

- External Displays is always navigable after Accessibility and before Version. No compatible candidate: show an explicit empty state and Rescan; unavailable discovery and initial scanning are separate states.
- Settings-only existing native inventory commands and change event are used. No new command for verification, no port open, device activation, persistent consent, streaming or firmware. A detected bridge is explicitly unverified; only sanitized COM labels are shown, never interface paths.
- Event-driven updates, no interval polling. Manual rescan queues passive discovery, clears outdated visible results; stale asynchronous reads are ignored with a generation token and disposed view cannot update. Native button, status live region, no focus movement on refresh; decorative icon, localized strings en-US/pt-BR/es/de-DE, scrollable navigation for long translated labels.
- Local 16/16 Node tests (14 prior accessibility contracts and 2 new state/model and passive Settings contracts). TypeScript build, rendered Chromium, Windows regression and MSIX check on CI; no claim of actual WebView2 or 200% usability until measured. Local physical board not attached or queried.
- Operational consent and verification UI is deliberately a subsequent gate; support, physical behavior, firmware, performance and provisioning are not yet proven. No automatic connection or flashing.
