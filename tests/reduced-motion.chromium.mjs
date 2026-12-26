// Exercise the actual island CSS under both media preferences, independent of
// the Windows runner's accessibility settings. No external test dependencies.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import ts from "typescript";

const root = fileURLToPath(new URL("../", import.meta.url));
const browser = [
  process.env.ProgramFiles && join(process.env.ProgramFiles, "Google", "Chrome", "Application", "chrome.exe"),
  process.env["ProgramFiles(x86)"] && join(process.env["ProgramFiles(x86)"], "Microsoft", "Edge", "Application", "msedge.exe"),
].find(path => path && existsSync(path));
assert.ok(browser, "Chromium browser not available");
const temp = await mkdtemp(join(tmpdir(), "pixelpulse-motion-"));
let processHandle;
let socket;
let launchError;
const pending = new Map();
let nextId = 0;

function command(method, params = {}) {
  const id = ++nextId;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      pending.delete(id);
      reject(new Error("CDP timeout: " + method));
    }, 10000);
    pending.set(id, { resolve, reject, timer });
    try {
      socket.send(JSON.stringify({ id, method, params }));
    } catch (error) {
      clearTimeout(timer);
      pending.delete(id);
      reject(error);
    }
  });
}

async function evaluate(expression) {
  const result = await command("Runtime.evaluate", { expression, returnByValue: true });
  assert.ok(!result.exceptionDetails, JSON.stringify(result.exceptionDetails));
  return result.result.value;
}

async function poll(fn, description) {
  const deadline = Date.now() + 30000;
  do {
    if (launchError) throw launchError;
    if (processHandle?.exitCode !== null) throw new Error("Chromium exited: " + processHandle.exitCode);
    const value = await fn();
    if (value) return value;
    await delay(100);
  } while (Date.now() < deadline);
  throw new Error("Timed out: " + description);
}

try {
  const css = (await Promise.all(["window.css", "accessibility.css"].map(name =>
    readFile(join(root, "src", "styles", name), "utf8")))).join("\n");
  const page = join(temp, "motion.html");
  await writeFile(page, '<!doctype html><meta charset="utf-8"><style>' + css +
    '</style><main id="island" data-mode="Expanded"><section id="details">Test</section></main>');
  const uri = pathToFileURL(page).href;
  processHandle = spawn(browser, [
    "--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check",
    "--disable-background-networking", "--remote-debugging-address=127.0.0.1",
    "--remote-debugging-port=0", "--user-data-dir=" + join(temp, "profile"), uri,
  ], { windowsHide: true, stdio: "ignore" });
  processHandle.on("error", error => { launchError = error; });
  const port = await poll(async () => {
    try {
      const first = (await readFile(join(temp, "profile", "DevToolsActivePort"), "utf8")).split(/\r?\n/)[0];
      return /^\d+$/.test(first) ? first : null;
    } catch { return null; }
  }, "isolated Chromium debug port");
  const target = await poll(async () => {
    try {
      const response = await fetch("http://127.0.0.1:" + port + "/json/list", {
        signal: AbortSignal.timeout(2000),
      });
      return (await response.json()).find(t => t.type === "page" && t.url === uri);
    } catch { return null; }
  }, "test page");

  // Connect only to our temporary browser and never to the user's profile.
  assert.ok(target.webSocketDebuggerUrl.startsWith("ws://127.0.0.1:" + port + "/"));
  socket = new WebSocket(target.webSocketDebuggerUrl);
  socket.addEventListener("message", event => {
    const msg = JSON.parse(event.data);
    const item = pending.get(msg.id);
    if (!item) return;
    clearTimeout(item.timer);
    pending.delete(msg.id);
    if (msg.error) item.reject(new Error(JSON.stringify(msg.error)));
    else item.resolve(msg.result);
  });
  await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("CDP connection timeout")), 10000);
    socket.addEventListener("open", () => { clearTimeout(timer); resolve(); }, { once: true });
    socket.addEventListener("error", () => { clearTimeout(timer); reject(new Error("CDP connection failed")); }, { once: true });
  });
  await poll(() => evaluate("Boolean(document.getElementById('details'))"), "CSS fixture ready");

  const read = () => evaluate(`(() => {
    const style = getComputedStyle(document.getElementById("details"));
    return { systemReduced: matchMedia("(prefers-reduced-motion: reduce)").matches,
             animation: style.animationName, duration: style.animationDuration };
  })()`);
  for (const reduced of [false, true]) {
    await command("Emulation.setEmulatedMedia", {
      features: [{ name: "prefers-reduced-motion", value: reduced ? "reduce" : "no-preference" }],
    });
    await poll(async () => (await read()).systemReduced === reduced, "media preference");
    const baseline = { systemReduced: reduced, animation: reduced ? "none" : "reveal", duration: reduced ? "0s" : "0.12s" };
    assert.deepEqual(await read(), baseline);
    await evaluate("document.documentElement.setAttribute('data-reduced-motion', '')");
    assert.deepEqual(await read(), { systemReduced: reduced, animation: "none", duration: "0s" });
    await evaluate("document.documentElement.removeAttribute('data-reduced-motion')");
    assert.deepEqual(await read(), baseline);
    console.log("MOTION_PASS systemReduced=" + reduced + "; baseline=" + baseline.animation +
      " " + baseline.duration + "; enabled=none 0s; restored=" + baseline.animation + " " + baseline.duration);
  }
  // Exercise the actual focus helper in Chromium. This checks the accessible
  // name and focus, not speech output from a particular screen reader.
  await command("Emulation.setFocusEmulationEnabled", { enabled: true });
  await command("Accessibility.enable");
  const source = await readFile(join(root, "src", "ui", "menu-readout.ts"), "utf8");
  const { outputText } = ts.transpileModule(source.replace("export function", "function"), {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.None }
  });
  await evaluate(outputText + "\n;globalThis.focusMenuReadout = focusMenuReadout;");
  await evaluate("document.getElementById('island').tabIndex = 0");
  const count = () => evaluate("document.querySelectorAll('[data-menu-readout]').length");
  assert.equal(await count(), 0);
  for (const mode of ["Collapsed", "Expanded"]) {
    await evaluate("document.getElementById('island').dataset.mode = " + JSON.stringify(mode));
    const label = "Hardware readout. CPU 11 percent. RAM 22 percent. GPU N/A. Disk 33 percent.";
    for (let repeat = 0; repeat < 2; repeat++) {
      assert.equal(await evaluate("focusMenuReadout(document.getElementById('island'), " + JSON.stringify(label) + ")"), true);
      assert.equal(await count(), 1);
      assert.equal(await evaluate("document.activeElement.tabIndex"), -1);
      const tree = await command("Accessibility.getFullAXTree");
      const focused = tree.nodes.find(node => node.role?.value === "group" &&
        node.name?.value === label && node.properties?.some(p => p.name === "focused" && p.value.value === true));
      assert.ok(focused, "Accessible tree must expose the focused named group");
    }
    await evaluate("document.getElementById('island').focus()");
    assert.equal(await count(), 0);
    console.log("READOUT_FOCUS_PASS mode=" + mode + "; repeated explicit focus; cleanup on blur");
  }

  // Exercise the real language selector in the same isolated Chromium profile.
  const languageSource = await readFile(join(root, "src", "ui", "language-select.ts"), "utf8");
  const languageScript = ts.transpileModule(languageSource
    .replace(/^import type[^\n]+\n/m, "").replace("export function", "function"), {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.None }
  }).outputText;
  await evaluate(languageScript + "\n;globalThis.createLanguageSelect = createLanguageSelect;");
  const settingsCss = await readFile(join(root, "src", "styles", "settings.css"), "utf8");
  await evaluate("document.head.append(Object.assign(document.createElement('style'), {textContent: " + JSON.stringify(settingsCss) + "}))");
  const expectedLanguages = ["Deutsch", "English (US)", "Español", "Português (Brasil)"];
  const rich = await evaluate("CSS.supports('appearance','base-select') && CSS.supports('selector(::picker(select))')");
  await evaluate("document.body.append(createLanguageSelect('en-US', 'Language', false))");
  assert.deepEqual(await evaluate("Array.from(document.querySelector('#language-select').options, o => o.textContent)"), expectedLanguages);
  assert.equal(await evaluate("document.querySelector('#language-select').value"), "en-US");
  await evaluate("document.querySelector('#language-select').focus()");
  const languageTree = await command("Accessibility.getFullAXTree");
  assert.ok(languageTree.nodes.some(n => n.role?.value === "combobox" && n.name?.value === "Language"), "Native language combobox accessible name");
  if (rich) {
    assert.deepEqual(await evaluate("Array.from(document.querySelectorAll('#language-select option .language-flag'), e => e.dataset.country)"), ["de", "us", "es", "br"]);
    assert.equal(await evaluate("document.querySelector('#language-select selectedcontent .language-flag').dataset.country"), "us");
    const flagBox = await evaluate("(() => { const f = document.querySelector('#language-select selectedcontent .language-flag'); const s = getComputedStyle(f); return { shadow: s.boxShadow, border: s.borderTopWidth, outline: s.outlineStyle, width: s.width, height: s.height, size: s.backgroundSize }; })()");
    assert.deepEqual(flagBox, { shadow: "none", border: "0px", outline: "none", width: "24px", height: "16px", size: "contain" });
    console.log("LANGUAGE_FLAG_FRAME_PASS no frame; original box and aspect fit");
    assert.equal(await evaluate("getComputedStyle(document.querySelector('#language-select')).appearance"), "base-select");
    await evaluate("document.querySelector('#language-select').value = 'pt-BR'");
    assert.equal(await evaluate("document.querySelector('#language-select selectedcontent .language-flag').dataset.country"), "br");
    await command("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
    await poll(() => evaluate("matchMedia('(forced-colors: active)').matches"), "forced colors");
    assert.equal(await evaluate("getComputedStyle(document.querySelector('#language-select option .language-flag')).display"), "none");
    assert.equal(await evaluate("document.querySelector('#language-select').value"), "pt-BR");
    await command("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "none" }] });
  }
  await evaluate("document.querySelector('#language-select').remove(); { const saved = CSS.supports; try { CSS.supports = () => false; document.body.append(createLanguageSelect('es', 'Language', true)); } finally { CSS.supports = saved; } }");
  assert.deepEqual(await evaluate("Array.from(document.querySelector('#language-select').options, o => o.textContent)"), expectedLanguages);
  assert.equal(await evaluate("document.querySelector('#language-select').value"), "es");
  assert.equal(await evaluate("document.querySelector('#language-select').disabled"), true);
  assert.equal(await evaluate("document.querySelectorAll('#language-select .language-flag').length"), 0);
  console.log("LANGUAGE_SELECT_PASS rich=" + rich + "; alphabetical names; selection; accessible combobox; native fallback");
} finally {
  if (socket?.readyState === WebSocket.OPEN) {
    // Browser.close may close the socket before acknowledging the command.
    socket.send(JSON.stringify({ id: ++nextId, method: "Browser.close" }));
    socket.close();
    for (let i = 0; i < 20 && processHandle?.exitCode === null; i++) await delay(100);
  }
  if (processHandle?.exitCode === null) processHandle.kill();
  await rm(temp, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
