import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = path => readFileSync(new URL("../" + path, import.meta.url), "utf8");
const catalog = JSON.parse(read("src/ui/locales.json"));
const css = read("src/styles/accessibility.css");
const settings = read("src/settings.html");

test("all locales contain exactly the same nonempty keys", () => {
  const expected = Object.keys(catalog["en-US"]).sort();
  assert.deepEqual(Object.keys(catalog).sort(), ["de-DE", "en-US", "es", "pt-BR"]);
  for (const locale of Object.values(catalog)) {
    assert.deepEqual(Object.keys(locale).sort(), expected);
    assert.ok(Object.values(locale).every(value => typeof value === "string" && value.trim()));
  }
});

test("Accessibility follows Language, before Version; live regions exist in both surfaces", () => {
  const sections = [...settings.matchAll(/data-section="([^"]+)"/g)].map(m => m[1]);
  assert.deepEqual(sections.slice(-4), ["language", "accessibility", "externalDisplays", "version"]);
  const island = read("src/index.html");
  assert.match(island, /id="summary" aria-hidden="true"/);
  assert.match(island, /class="metrics" aria-hidden="true"/);
  assert.match(island, /id="accessible-readout"[^>]+aria-live="off"/);
  assert.doesNotMatch(island, /role="progressbar"|<output\b/);
  assert.doesNotMatch(read("src/ui/metrics.ts"), /aria-valuenow|role", "progressbar/);
  for (const html of [settings, island]) {
    assert.match(html, /id="metric-announcement"[^>]+role="status"[^>]+aria-atomic="true"/);
  }
});

function luminance(hex) {
  const channels = hex.slice(1).match(/../g).map(v => parseInt(v, 16) / 255)
    .map(v => v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
}
function ratio(a, b) {
  const [lo, hi] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (hi + 0.05) / (lo + 0.05);
}
for (const name of ["high-contrast-dark", "high-contrast-light", "color-vision"]) {
  test(name + " color tokens meet AA target pairs", () => {
    const block = css.split('data-palette="' + name + '"] {')[1].split("}")[0];
    const tokens = Object.fromEntries([...block.matchAll(/--([\w-]+):\s*(#[\da-f]{6})/gi)].map(m => [m[1], m[2]]));
    const pairs = [
      ...["surface-opaque", "a-nav", "a-active", "a-select", "a-feedback"].flatMap(bg =>
        ["text-primary", "text-secondary"].map(fg => [fg, bg, 4.5])),
      ...["cpu", "ram", "gpu", "ssd"].map(metric => [metric + "-base", "surface-opaque", 3]),
      ...["surface-opaque", "a-nav", "a-active", "a-select"].map(bg => ["a-focus", bg, 3]),
      ["edge", "surface-opaque", 3],
      ["cpu-light", "surface-opaque", 4.5]
    ];
    for (const [fg, bg, target] of pairs) {
      assert.ok(tokens[fg] && tokens[bg], fg + " and " + bg + " must exist");
      const result = ratio(tokens[fg], tokens[bg]);
      assert.ok(result >= target, fg + "/" + bg + ": " + result.toFixed(2));
    }
  });
}

test("palette previews retain native options, accessible labels and feature fallback", () => {
  const source = read("src/settings.ts");
  const styles = read("src/styles/settings.css");
  const tokens = read("src/styles/tokens.css");
  assert.match(source, /select\.name = "palette"/);
  assert.match(source, /entry\.value = key/);
  assert.match(source, /sample\.setAttribute\("aria-hidden", "true"\)/);
  assert.match(source, /entry\.append\(palettePreview\(key\), title\)/);
  assert.match(source, /entry\.textContent = t\(text\)/);
  assert.match(source, /CSS\.supports\("appearance", "base-select"\)/);
  assert.match(styles, /#palette, #palette::picker\(select\) \{ appearance: base-select; \}/);
  assert.match(styles, /@media \(forced-colors: active\)[\s\S]*?\.palette-preview, \.palette-fallback \{ display: none/);
  assert.match(tokens, /:root,\s*\.palette-preview \{/);
  for (const name of ["high-contrast-dark", "high-contrast-light", "color-vision"]) {
    assert.ok(css.includes('.palette-preview[data-palette="' + name + '"]'));
  }
  for (const metric of ["cpu", "ram", "gpu", "ssd"]) {
    assert.ok(styles.includes(".palette-swatch." + metric + " { background: var(--" + metric + "-base); }"));
  }
});


test("explicit readout is separate from render and offers a native menu route", () => {
  const main = read("src/main.ts");
  assert.match(main, /event.key.toLowerCase\(\) === "m" && event.ctrlKey && event.shiftKey/);
  assert.match(main, /listen\("read-metrics-requested"/);
  assert.doesNotMatch(main.match(/function render\(\): void \{[^}]*\}/)[0], /updateAccessibleSnapshot|requestReadout|announcement/);
  assert.match(read("src-tauri/src/commands.rs"), /READ_MENU_ID/);
  for (const locale of Object.values(catalog)) assert.ok(locale.metricCpu && locale.metricRam && locale.metricGpu);
});
test("reduce motion disables reveal and animated resizing; German retains the pixel typeface", () => {
  assert.match(css, /data-reduced-motion\] #island #details \{ animation: none; \}/);
  assert.match(read("src/main.ts"), /reduced_motion \|\| matchMedia\("\(prefers-reduced-motion: reduce\)"\).matches \? 0 : 155/);
  assert.doesNotMatch(css, /:lang\(de\)[^{]*\{[^}]*font-family:/);
});
test("General keeps the taskbar preference optional and tray recovery in place", () => {
  assert.match(settings, /data-section="general"/);
  const tray = read("src-tauri/src/tray.rs");
  assert.ok(tray.indexOf(".build(app)?") < tray.indexOf("set_skip_taskbar(true)"));
  assert.match(tray, /set_skip_taskbar\(false\)/);
  assert.match(read("src-tauri/src/settings.rs"), /pub hide_taskbar: bool/);
});

test("native readout waits for popup, restores focus and uses a single semantic focus route", () => {
  const main = read("src/main.ts");
  const native = read("src-tauri/src/lib.rs");
  const helper = read("src/ui/menu-readout.ts");
  assert.match(main, /await Promise\.race\(\[/);
  assert.match(main, /document\.hasFocus\(\) && !document.hidden/);
  assert.match(main, /await invoke\("focus_readout"\)/);
  assert.match(main, /if \(island && focusMenuReadout\(island, label\)\) return/);
  assert.match(native, /READ_MENU_ID[\s\S]*?emit_to\("main", "read-metrics-requested"/);
  assert.match(read("src-tauri/src/commands.rs"), /pub fn focus_readout[\s\S]*?island_only\(&window\)\?[\s\S]*?window.set_focus\(\)/);
  assert.match(helper, /target.tabIndex = -1/);
  assert.match(helper, /target.setAttribute\("aria-label", label\)/);
  assert.match(helper, /target.addEventListener\("blur",/);
  assert.match(helper, /document.activeElement === target/);
});
test("comma shortcut is spelled out in every spoken locale", () => {
  const words = {"en-US":"Control plus comma","pt-BR":"Control mais vírgula","es":"Control más coma","de-DE":"Strg plus Komma"};
  for (const [locale, word] of Object.entries(words)) {
    assert.ok(catalog[locale].island.includes(word));
    assert.ok(catalog[locale].cachedMetricsNote.includes(word));
  }
});

test("language picker retains native alphabetical names and decorative local flags", () => {
  const source = read("src/ui/language-select.ts");
  const settingsSource = read("src/settings.ts");
  const styles = read("src/styles/settings.css");
  const choices = [...source.matchAll(/\["([^"]+)", "([^"]+)", "([^"]+)"\]/g)].map(m => m.slice(1));
  assert.deepEqual(choices, [
    ["de-DE", "Deutsch", "de"], ["en-US", "English (US)", "us"],
    ["es", "Español", "es"], ["pt-BR", "Português (Brasil)", "br"],
  ]);
  assert.match(source, /flag.setAttribute\("aria-hidden", "true"\)/);
  assert.match(source, /option.append\(title, flag\)/);
  assert.match(source, /option.textContent = name/);
  assert.match(source, /option.lang = value/);
  assert.match(settingsSource, /createLanguageSelect\(config\?\.preferences\.language/);
  assert.match(settingsSource, /changePreference\("set_language", \{ language \}, "#language-select"\)/);
  assert.match(styles, /#language-select, #language-select::picker\(select\) \{ appearance: base-select; \}/);
  assert.match(styles, /@media \(forced-colors: active\)[\s\S]*?\.language-flag \{ display: none/);
  const flagStyle = styles.match(/\.language-flag \{([^}]+)\}/)[1];
  assert.match(flagStyle, /width: 24px/);
  assert.match(flagStyle, /height: 16px/);
  assert.match(flagStyle, /margin-inline-start: auto/);
  assert.match(flagStyle, /background-size: contain/);
  assert.doesNotMatch(flagStyle, /(?:box-shadow|border|outline|padding)(?:-[\w-]+)?:/);
  for (const [, , country] of choices) {
    assert.ok(styles.includes('url("../assets/flags/' + country + '.svg")'));
    assert.match(read("src/assets/flags/" + country + ".svg"), /^<svg /);
  }
});

test("pause is exposed by an accessible native button and menu, with a non-color visual state", () => {
  const source = read("src/settings.ts");
  assert.match(source, /pause\.type = "button"/);
  assert.match(source, /pause\.setAttribute\("aria-describedby", pauseStatus\.id\)/);
  assert.match(source, /set_monitoring_paused/);
  assert.match(read("src-tauri/src/commands.rs"), /PAUSE_MENU_ID/);
  assert.match(read("src/main.ts"), /if \(monitoringPaused\) return;/);
  assert.match(read("src/styles/window.css"), /data-monitoring-paused\] \.dots::before/);
  assert.match(read("src-tauri/src/cache/mod.rs"), /frozen\.as_ref\(\)\.unwrap_or\(&cache\.latest\)/);
  for (const locale of Object.values(catalog)) assert.ok(locale.pauseMonitoring && locale.resumeMonitoring && locale.monitoringPaused);
});

test("larger text and readable font deliberately use the system typeface", () => {
  assert.match(css, /data-readable-font[\s\S]{0,240}data-larger-text[^{}]+\{ font-family: system-ui, sans-serif; \}/);
});

test("external display discovery state never promotes a bridge candidate to a verified display", async () => {
  const { discoveryState, candidatePort } = await import("../src/ui/external-display-model.ts");
  const candidate = { interface_id: "private-device-id", port_name: "com3" };
  const baseline = { revision: 1, ready: true, available: true, candidates: [] };
  assert.equal(discoveryState({...baseline, ready:false}), "displayScanning");
  assert.equal(discoveryState({...baseline, available:false, candidates:[candidate]}), "displayUnavailable");
  assert.equal(discoveryState(baseline), "displayEmpty");
  assert.equal(discoveryState({...baseline,candidates:[candidate]}), "displayCandidates");
  assert.equal(candidatePort(candidate), "COM3");
  assert.equal(candidatePort({...candidate,port_name:null}), null);
  assert.equal(candidatePort({...candidate,port_name:"COM0"}), null);
  assert.equal(candidatePort({...candidate,port_name:"arbitrary-device-path"}), null);
});

test("external display Settings discovery remains passive and has a stable keyboard-accessible rescan control", () => {
  const view = read("src/ui/external-display.ts");
  const source = read("src/settings.ts");
  assert.match(source, /external-displays-changed/);
  assert.match(source, /externalView\?\.dispose\(\)/);
  assert.match(view, /rescan\.type = "button"/);
  assert.match(view, /setAttribute\("role", "status"\)/);
  assert.match(view, /setAttribute\("aria-describedby", status\.id\)/);
  assert.match(view, /invoke<DiscoverySnapshot>\("get_external_displays"\)/);
  assert.match(view, /invoke\("rescan_external_displays"\)/);
  assert.doesNotMatch(view, /request_verification|verify_native|setInterval|innerHTML/);
  for (const locale of Object.values(catalog)) {
    for (const key of ["externalDisplays", "displayRescan", "displayScanning", "displayUnavailable", "displayEmpty", "displayCandidates", "displayCandidate", "displayPortUnknown", "displayDiscoveryNote"]) assert.ok(locale[key]);
  }
});

test("verification eligibility needs an explicit selection and fresh one-shot consent", async () => {
  const { canVerify, verificationMessage } = await import("../src/ui/external-display-model.ts");
  const candidate = { interface_id: "opaque", port_name: "COM3" };
  const snapshot = { revision: 2, ready: true, available: true, candidates: [candidate] };
  assert.equal(canVerify(snapshot, candidate, true, false), true);
  assert.equal(canVerify(snapshot, undefined, true, false), false);
  assert.equal(canVerify(snapshot, candidate, false, false), false);
  assert.equal(canVerify(snapshot, candidate, true, true), false);
  assert.equal(canVerify({...snapshot, candidates: []}, candidate, true, false), false);
  assert.equal(canVerify({...snapshot, ready: false}, candidate, true, false), false);
  assert.equal(canVerify({...snapshot, available: false}, candidate, true, false), false);
  assert.equal(verificationMessage("compatible"), "displayCompatible");
  assert.equal(verificationMessage("busy"), "displayBusy");
  assert.equal(verificationMessage("stale"), "displayStale");
  assert.equal(verificationMessage("disconnected"), "displayDisconnected");
  assert.equal(verificationMessage("timeout"), "displayTimeout");
  assert.equal(verificationMessage("incompatible"), "displayIncompatible");
  assert.equal(verificationMessage("denied"), "displayDenied");
  assert.equal(verificationMessage("unknown"), "displayVerifyUnavailable");
});

test("external verification is Settings-only, explicitly approved, and never activates a display", () => {
  const view = read("src/ui/external-display.ts");
  const native = read("src-tauri/src/external_display/mod.rs");
  const lib = read("src-tauri/src/lib.rs");
  assert.match(view, /radio\.type = "radio"/);
  assert.match(view, /consent\.type = "checkbox"/);
  assert.match(view, /verify\.addEventListener\("click", async/);
  assert.match(view, /consent\.checked = false; \/\/ one attempt only/);
  assert.match(view, /invoke<string>\("verify_external_display"/);
  assert.match(view, /snapshot\?\.revision === revision/);
  assert.match(native, /pub async fn verify_external_display/);
  assert.match(native, /if !explicitly_approved/);
  assert.match(native, /window\.label\(\) != "settings"/);
  assert.match(native, /spawn_blocking/);
  assert.match(lib, /external_display::verify_external_display/);
  assert.doesNotMatch(view, /setInterval|activate_display|flash_firmware|innerHTML/);
  for (const locale of Object.values(catalog)) {
    for (const key of ["displaySelect","displayConsent","displayVerify","displayVerifying","displayCompatible","displayDenied","displayBusy","displayStale","displayDisconnected","displayTimeout","displayIncompatible","displayVerifyUnavailable"]) assert.ok(locale[key]);
  }
});

test("verification guidance reflects selection, consent, busy and stale states", async () => {
  const { canVerify, verificationHint } = await import("../src/ui/external-display-model.ts");
  const candidate = { interface_id: "opaque", port_name: "COM3" };
  const snapshot = { revision: 2, ready: true, available: true, candidates: [candidate] };
  for (const [current, selection, consent, busy, hint] of [
    [snapshot, undefined, false, false, "displayHintSelect"],
    [snapshot, candidate, false, false, "displayHintAuthorize"],
    [snapshot, candidate, true, false, "displayHintReady"],
    [snapshot, candidate, true, true, "displayHintBusy"],
    [undefined, candidate, true, false, "displayHintSelect"],
    [{...snapshot, candidates: []}, candidate, true, false, "displayHintSelect"],
    [{...snapshot, ready: false}, candidate, true, false, "displayHintSelect"],
    [{...snapshot, available: false}, candidate, true, false, "displayHintSelect"],
  ]) {
    assert.equal(verificationHint(current, selection, consent, busy), hint);
    assert.equal(canVerify(current, selection, consent, busy), hint === "displayHintReady");
    for (const locale of Object.values(catalog)) assert.ok(locale[hint]);
  }
});
test("verification guidance is visible, focusable via button description and blocks unauthorized activation", () => {
  const view = read("src/ui/external-display.ts");
  const styles = read("src/styles/settings.css");
  assert.match(view, /hint\.id = "external-display-hint"/);
  assert.match(view, /verify\.setAttribute\("aria-describedby", `\$\{hint\.id\} \$\{result\.id\}`\)/);
  assert.match(view, /choices\.append\(legend, list, consentLabel, verify, hint\)/);
  assert.match(view, /verify\.setAttribute\("aria-disabled", String\(!canVerify\(/);
  assert.match(view, /if \(hint\.textContent !== guidance\) hint\.textContent = guidance/);
  assert.match(view, /if \(disposed \|\| !snapshot \|\| !selected \|\| !canVerify\([^\n]+\)\) return;/);
  assert.doesNotMatch(view, /verify\.disabled\s*=/);
  assert.match(styles, /#external-display-verify\[aria-disabled="true"\]/);
  assert.match(styles, /#external-display-hint \{[^}]+color: var\(--text-primary\)/);
});

test("pairing is a separate explicit decision and does not send telemetry or firmware", () => {
  const view = read("src/ui/external-display.ts");
  const native = read("src-tauri/src/external_display/mod.rs");
  const policy = read("src-tauri/src/external_display/pairing.rs");
  assert.match(view, /invoke\("set_external_pairing", \{ receipt, decision \}\)/);
  assert.match(view, /invoke\("forget_external_pairing"\)/);
  assert.match(native, /pairing\.offer\(&snapshot, revision, &interface_id, display\)/);
  assert.match(policy, /Decision::NotNow/);
  assert.match(policy, /p\.revision == snapshot\.revision/);
  assert.match(policy, /c\.interface_id == self\.interface_id/);
  assert.match(policy, /self\.device_id == display\.device_id/);
  assert.doesNotMatch(view, /setInterval|flash_firmware|activate_display/);
  for (const locale of Object.values(catalog)) {
    for (const key of ["displayAlwaysUse","displayUseOnce","displayNotNow","displayForget","displayPairingOffline","displayPairingAvailable","displayPairingUnverified"]) assert.ok(locale[key]);
  }
});

test("metric sharing requires separate consent and a compatible paired receiver", async () => {
  const { canStartTelemetry, telemetryActive } = await import("../src/ui/external-display-model.ts");
  assert.equal(canStartTelemetry(undefined, true, false), false);
  assert.equal(canStartTelemetry({state:"idle",eligible:false}, true, false), false);
  assert.equal(canStartTelemetry({state:"idle",eligible:true}, false, false), false);
  assert.equal(canStartTelemetry({state:"idle",eligible:true}, true, true), false);
  assert.equal(canStartTelemetry({state:"idle",eligible:true}, true, false), true);
  for (const state of ["starting","sharing","stopping"]) {
    assert.equal(telemetryActive({state,eligible:true}), true);
    assert.equal(canStartTelemetry({state,eligible:true}, true, false), false);
  }
  assert.equal(canStartTelemetry({state:"unsupported",eligible:true}, true, false), false);
  const view = read("src/ui/external-display.ts");
  assert.match(view, /metricConsent\.type = "checkbox"/);
  assert.match(view, /invoke\("start_external_telemetry"/);
  assert.match(view, /invoke\("stop_external_telemetry"\)/);
  assert.match(view, /telemetryStatus\.setAttribute\("role", "status"\)/);
  for (const locale of Object.values(catalog)) {
    for (const key of ["displayTelemetry","displayTelemetryConsent","displayTelemetryStart","displayTelemetryStop","displayTelemetryIdle","displayTelemetryStarting","displayTelemetrySharing","displayTelemetryStopping","displayTelemetryStopped","displayTelemetryFailed","displayTelemetryUnsupported","displayTelemetryUnavailable"]) assert.ok(locale[key]);
  }
});
