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
  assert.deepEqual(sections.slice(-3), ["language", "accessibility", "version"]);
  const island = read("src/index.html");
  for (const output of island.matchAll(/<output\b[^>]*>/g)) assert.match(output[0], /aria-live="off"/);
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
