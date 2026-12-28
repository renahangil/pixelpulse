// SPDX-License-Identifier: GPL-3.0-only
// Pure presentation contract; caller supplies authorized, normalized quota data.
export function durationLabel(minutes) {
  if (minutes === 300) return '5H';
  if (minutes === 10080) return 'WEEKLY';
  return minutes % 60 === 0 ? `${minutes / 60}H` : `${minutes}M`;
}
export function quotaPresentation(snapshot) {
  if (snapshot?.enabled !== true) return [];
  return ['chatgpt', 'claude'].flatMap(id => {
    const provider = snapshot.providers?.[id];
    if (provider?.enabled !== true) return [];
    const windows = [];
    for (const w of Array.isArray(provider.windows) ? provider.windows : []) {
      if (!Number.isSafeInteger(w?.minutes) || w.minutes <= 0 || w.minutes > 0xffffffff) continue;
      const duplicate = windows.find(x => x.minutes === w.minutes);
      if (duplicate) { duplicate.state = 'unavailable'; duplicate.usedPercent = null; duplicate.resetsAt = null; continue; }
      const fresh = w.state === 'current' && typeof w.usedPercent === 'number' && Number.isFinite(w.usedPercent) && w.usedPercent >= 0 && w.usedPercent <= 100;
      windows.push({ minutes: w.minutes, label: durationLabel(w.minutes), state: fresh ? 'current' : w.state === 'stale' ? 'stale' : 'unavailable', usedPercent: fresh ? w.usedPercent : null, resetsAt: Number.isSafeInteger(w.resetsAt) && w.resetsAt > 0 ? w.resetsAt : null });
    }
    windows.sort((a,b) => a.minutes-b.minutes);
    let highest = null;
    for (const w of windows) if (w.state === 'current' && (highest === null || w.usedPercent > highest.usedPercent)) highest = w;
    return [{ id, name: id === 'chatgpt' ? 'ChatGPT' : 'Claude', windows, highest, state: highest ? 'current' : windows.some(w => w.state === 'stale') ? 'stale' : 'unavailable' }];
  });
}
const previous = new WeakMap();
function el(doc, tag, cls, content) {
  const node = doc.createElement(tag); node.className = cls;
  if (content !== undefined) node.textContent = content;
  return node;
}
// No live regions: the host's existing on-demand / accessibility policy owns announcements.
export function renderAiUsage(container, snapshot, expanded, strings, formatReset) {
  const providers = quotaPresentation(snapshot);
  const signature = JSON.stringify([providers, expanded, strings, providers.map(p => p.windows.map(w => w.resetsAt && formatReset(w.resetsAt)))]);
  if (previous.get(container) === signature) return;
  previous.set(container, signature);
  container.hidden = !providers.length;
  container.className = `ai-usage ${expanded ? 'ai-expanded' : 'ai-collapsed'}`;
  const doc = container.ownerDocument;
  const fragment = doc.createDocumentFragment();
  for (const p of providers) {
    const item = el(doc, 'section', 'ai-provider');
    item.setAttribute('aria-label', p.name);
    item.append(el(doc, 'span', 'ai-name pixel-label', p.name));
    const value = w => w?.state === 'current' ? `${Math.round(w.usedPercent)}%` : strings[w?.state ?? p.state] ?? strings.unavailable;
    if (!expanded) {
      const summary = el(doc, 'span', 'ai-summary pixel-number', p.highest ? `${p.highest.label} ${value(p.highest)}` : value(null));
      item.append(summary);
    } else {
      for (const w of p.windows) {
        const row = el(doc, 'div', 'ai-window');
        row.append(el(doc, 'span', 'pixel-label', w.label));
        const bar = el(doc, 'span', 'bar ai-bar'); bar.setAttribute('aria-hidden','true');
        const n = w.state === 'current' ? Math.round(w.usedPercent * 16 / 100) : 0;
        for (let i=0; i<16; i++) bar.append(el(doc, 'span', i<n ? 'block ai-lit' : 'block'));
        row.append(bar, el(doc, 'span', 'ai-value pixel-number', value(w)));
        if (w.resetsAt !== null && w.state === 'current') row.append(el(doc, 'span', 'ai-reset', `${strings.reset}: ${formatReset(w.resetsAt)}`));
        item.append(row);
      }
      if (!p.windows.length) item.append(el(doc, 'span', 'ai-value', strings.unavailable));
    }
    fragment.append(item);
  }
  container.replaceChildren(fragment);
}
