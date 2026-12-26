# Accessibility conformance roadmap — WCAG 2.2 AA / WCAG2ICT

Baseline: PixelPulse 1.2.0.0 development, F2 main commit 18b77e038e0b7f3a18d0181d31ea05898b20334a; CI #36 (https://github.com/renahangil/pixelpulse/actions/runs/51967114882). This is an engineering gap register, **not a conformance claim or certification**. Scope: island, Settings, native menus/tray, installer, and future external display/AI surfaces. WCAG2ICT is informative guidance for interpreting the WCAG criteria in non-web software. Sources: https://www.w3.org/TR/WCAG22/ and https://www.w3.org/TR/wcag2ict/.

Status legend: P = partial evidence or implementation, not confirmed across scope; U = unassessed; N = potentially not applicable, verify scope; R = release work in progress. No criterion is declared fully conformant solely from static or automated testing. The F2 owner accepted NVDA/Narrator and visual regression tests, including an initial single NVDA focus readout; these are environment-specific, not certification.

| WCAG SC (level) | Status | Evidence / next action |
|---|---|---|
| 1.1.1 A | P | Decorative metrics/flags hidden, equivalent cached metrics; inventory all icons and accessible names. |
| 1.2.1–1.2.3 A; 1.2.4–1.2.5 AA | N | No authored time-based media in current app; review future media. |
| 1.3.1 A | P | Native controls, labels, lists; verify all relationships and UIA tree. |
| 1.3.2 A | P | Screen reader navigation validated in F2; verify all reading orders. |
| 1.3.3 A | P | Text alongside visual cues; audit all instructions. |
| 1.3.4 AA | U | Review desktop resizing/orientation applicability and fixed island. |
| 1.3.5 AA | N | No user personal-information fields in current scope; re-evaluate AI connection. |
| 1.4.1 A | P | Numeric values and palette patterns, audit all color-dependent states. |
| 1.4.2 A | N | No automatic audio; optional user-triggered screen reader output. |
| 1.4.3 AA | P | Automated selected optional palette token pairs; audit default/material, actual rendered states and native menus. |
| 1.4.4 AA | P | User tested 200% Windows scaling and Larger text; verify every surface and text scaling. |
| 1.4.5 AA | P | Real text and decorative graphics; audit remaining artwork/text. |
| 1.4.10 AA | U | Verify reflow at narrow layouts, WCAG2ICT applicability and exceptions; avoid obscured controls. |
| 1.4.11 AA | P | Selected focus and graphic contrast tested; audit default, controls, forced colors and tray. |
| 1.4.12 AA | U | Automated text spacing layout and overflow audit; manual confirmation next release. |
| 1.4.13 AA | P | Hover/pin behavior implemented; verify dismissible, hoverable, persistent content as applicable. |
| 2.1.1 A | P | F2 NVDA/Narrator keyboard navigation; audit full native and new surfaces. |
| 2.1.2 A | P | Escape/navigation tested; audit all focus traps. |
| 2.1.4 A | P | Readout shortcut uses modifiers; review all single-key shortcuts. |
| 2.2.1 A | N | No task timeouts identified; check async flows and future sign-in. |
| 2.2.2 A | R | Add Pause/Resume this release; freeze presented snapshot, preserve sampling policy, visible non-color state, accessible controls. |
| 2.3.1 A | P | Reduced motion available; verify flashing thresholds across every surface. |
| 2.4.1 A | U | Review bypass mechanisms under WCAG2ICT where repeated blocks apply. |
| 2.4.2 A | P | Named windows; verify native names and new windows. |
| 2.4.3 A | P | F2 keyboard focus tests; audit ordering and focus restoration. |
| 2.4.4 A | P | Review all link names and contextual purpose. |
| 2.4.5 AA | N | Review applicability to sets of software per WCAG2ICT. |
| 2.4.6 AA | P | Localized headings and labels; audit semantic clarity. |
| 2.4.7 AA | P | Focus styles and keyboard tests; cover native and default palette. |
| 2.4.11 AA | U | Verify focus not obscured during 200%/small viewport, overlay and island interaction. |
| 2.5.1 A | N | No multi-point/path gestures in baseline; reevaluate touch display. |
| 2.5.2 A | U | Audit pointer cancellation on all click/touch controls. |
| 2.5.3 A | P | Native labels; verify visible text matches accessible names. |
| 2.5.4 A | N | No motion actuation in baseline; reevaluate external hardware. |
| 2.5.7 AA | N | No required dragging identified; audit movement and future UI. |
| 2.5.8 AA | U | Measure pointer target minimum size and spacing/exceptions. |
| 3.1.1 A | P | App language attribute and locale keys; audit native and installer. |
| 3.1.2 AA | P | Language option lang attributes; verify mixed-language pronunciation. |
| 3.2.1 A | P | Stable focus readout; audit no unexpected context changes on focus. |
| 3.2.2 A | P | Controls reviewed in F2; audit changes, consent and status. |
| 3.2.3 AA | N | Review WCAG2ICT set-of-software scope and consistency. |
| 3.2.4 AA | P | Shared localization and repeated controls; audit consistency. |
| 3.2.6 A | N | Review scope of repeated help mechanisms; future help documentation. |
| 3.3.1 A | P | Error feedback exists; audit accessible error messages in all input flows. |
| 3.3.2 A | P | Native labels and notes; audit new configuration and connection flows. |
| 3.3.3 AA | U | Provide actionable suggestions for recoverable errors as applicable. |
| 3.3.4 AA | N | No legal/financial/test submissions in baseline; review deletion or destructive settings. |
| 3.3.7 A | N | No repeated entry flow in baseline; review future onboarding. |
| 3.3.8 AA | N | No authentication in baseline; reevaluate AI provider connection. |
| 4.1.2 A | P | Native controls, selected states, semantic snapshot; review full accessibility tree, native menus and tray. |
| 4.1.3 AA | P | On-demand announcements; audit status and error messages without stealing focus. |

## Release scope and validation

- 1.2.0.0: retain approved F2 accessibility; implement Pause/Resume only. Run automated regression, locale parity, contrasting token checks, semantic contracts, reduced-motion and existing Chromium/Windows CI checks. Record results by revision. No new broad manual audit for this release by owner decision (2026-12-26). No blanket WCAG AA claim.
- Next release: inventory applicable criteria (including each new feature), record objective per-surface evidence, automate rendered accessibility/contrast, layout/reflow, text spacing, pointer target geometry, input and focus tests. Instrumented tests do not substitute for human assistive-technology review. Then perform manual keyboard-only, NVDA, Narrator, forced colors, scale, touch, native menus and installer tests, document exceptions and independent review. Only after all applicable criteria have verified evidence may a scoped conformance statement be reconsidered.
- Preserve user's choice of default appearance; Larger text and Readable font intentionally use system typeface. WCAG does not mandate a particular font. Track typography/spacing and language coverage in next audit.

## Automated baseline spot check (opaque default token pairs)

Relative luminance calculation against `surface-opaque`: `text-primary` 10.71:1; `text-secondary` 4.78:1; `cpu-base` 4.36:1; `ram-base` 4.02:1; `gpu-base` 4.96:1; `ssd-base` 4.77:1. These are token-level ratios only; alpha compositing, focus/hover, native UI, and actual rendered text still require verification. No redesign in this release.
