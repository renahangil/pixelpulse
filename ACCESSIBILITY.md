# Accessibility — PixelPulse

PixelPulse targets WCAG 2.2 Level AA where applicable to its desktop WebView2 interface. This is a development target, not a claim of certified conformance.

## Current implementation (1.2.0.0 candidate)

Keyboard navigation, native controls, labels, a stable text alternative for the hardware meters and accessible Settings remain available regardless of optional visual settings. Optional preferences start off, with the original palette as default. The Accessibility page follows Language.

- High-contrast dark/light and a color-vision-friendly palette (numeric labels and patterns; color is not the only signal). The native palette selector shows a decorative sample of text, surface and metric colors in each option on supported WebView2 runtimes. Older runtimes retain a native text selector with a separate visual sample list. Windows forced-colors mode suppresses samples. Switching palettes still requires selection; opening the list does not change preferences.
- Language selection uses native alphabetically ordered language names; modern WebView2 shows decorative, bundled country markers beside the text. Older runtimes and Windows forced-colors retain the text-only native control. The flags are visual shorthand, not a restriction on language availability by country.
- System-font option, larger text, reduced motion, and Windows forced-colors support.
- Press Alt+Tab to find PixelPulse without changing its startup focus behavior. Enter/Space pins or unpins the focused island; Escape unpins; Ctrl+, (Control plus comma) opens Settings; Shift+F10 opens the island context menu. Settings is navigable with Tab/Shift+Tab and native controls.
- Under Accessibility, select Read latest metrics to inspect the latest cached hardware sample in a text list. It is not an independent collector; the cache can be old when sampling is paused. Unknown values are N/A, not zero.
- Turn on on-demand announcements if desired. The explicit Read action and Ctrl+Shift+M on the focused island update a screen-reader live region. Read latest metrics in the native island context menu instead focuses a transient semantic group with the same cached text after the popup closes; it adds no sequential tab stop and uses the live region only if the group cannot be focused. Visual meters are excluded from the accessibility tree so changing samples do not trigger continuous screen-reader speech. The equivalent complete text snapshot updates on focus or an explicit request, independently of the optional live announcement. No automatic continuous speech or forced focus is intended; selecting the explicit native Read action restores island focus after the popup closes, and presents the focused readout. The initial focus may read the stable snapshot once; it does not continuously announce changing metrics. The key name for comma is written out in accessible labels. This uses the WebView2 accessibility tree exposed to Windows; no NVDA-specific integration, add-on, or speech driver is required.

- General includes Startup and the optional taskbar visibility setting. The taskbar icon is visible by default; the native tray uses an optimized version of the same brand artwork and remains available to restore it, open Settings or exit. If the tray cannot initialize, the taskbar remains visible.

## Validation status

| Area | Status |
| --- | --- |
| Locale completeness and palette contrast | Automated checks provided; see the CI report for the exact candidate. |
| Keyboard, focus, forced colors, 100–200% scaling | Manual validation required on Windows desktop. |
| NVDA and Narrator | Manual validation required; compatibility not yet certified. |
| Windows 10/11 | Windows 11 remains the current baseline; Windows 10 deployment and compatibility require release-gate validation. |
| German | Initial complete German catalog; native-speaker and visual review required before release. |

Report accessibility barriers through [GitHub Issues](https://github.com/renahangil/pixelpulse/issues) with Windows build, PixelPulse version, assistive technology/version, and reproduction steps. Do not include personal or sensitive data.

Contributors must preserve keyboard operation, focus visibility, semantic names and values, system contrast, reduced motion, and text alternatives. Apply [WCAG 2.2](https://www.w3.org/TR/WCAG22/) contrast targets (4.5:1 ordinary text, 3:1 large text and meaningful non-text graphics), test both themes, and distinguish unknown or stale readings from measured zero. Do not represent automated tests as screen-reader certification.

Maintainer: Renahan Gil.

### LocalTest manual validation

Use the isolated standalone launcher described in [Release procedure](docs/RELEASING.md).
Validate keyboard focus, native palette option names and selection, on-demand
metric readout, optional announcements, forced colors and readable typography
with NVDA and Windows Narrator separately. Verify that the production settings
and Windows startup registration remain unchanged. The result is a manual
compatibility check, not a blanket WCAG compliance certification.
