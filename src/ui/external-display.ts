import { invoke } from "@tauri-apps/api/core";
import { t, type TextKey } from "./i18n";

import { candidatePort, discoveryState, type DiscoverySnapshot } from "./external-display-model";

export interface ExternalDisplaysView {
  refresh(): Promise<void>;
  dispose(): void;
}

export function mountExternalDisplays(panel: HTMLElement): ExternalDisplaysView {
  const explanation = document.createElement("p");
  explanation.className = "note";
  explanation.textContent = t("displayDiscoveryNote");
  const rescan = document.createElement("button");
  rescan.type = "button";
  rescan.id = "external-display-rescan";
  rescan.textContent = t("displayRescan");
  const status = document.createElement("p");
  status.id = "external-display-status";
  status.setAttribute("role", "status");
  status.setAttribute("aria-atomic", "true");
  rescan.setAttribute("aria-describedby", status.id);
  const list = document.createElement("ul");
  list.className = "external-display-list";
  list.hidden = true;
  panel.append(explanation, rescan, status, list);

  let disposed = false;
  let generation = 0;
  let requesting = false;
  function renderStatus(key: TextKey): void {
    if (status.textContent !== t(key)) status.textContent = t(key);
  }
  function clearList(): void {
    list.replaceChildren();
    list.hidden = true;
  }
  async function refresh(): Promise<void> {
    if (disposed) return;
    const token = ++generation;
    try {
      const snapshot = await invoke<DiscoverySnapshot>("get_external_displays");
      if (disposed || token !== generation) return;
      const state = discoveryState(snapshot);
      renderStatus(state);
      clearList();
      if (state !== "displayCandidates") return;
      for (const candidate of snapshot.candidates) {
        const row = document.createElement("li");
        const label = document.createElement("strong");
        label.textContent = candidatePort(candidate) ?? t("displayPortUnknown");
        const detail = document.createElement("span");
        detail.textContent = t("displayCandidate");
        row.append(label, detail);
        list.append(row);
      }
      list.hidden = false;
    } catch {
      if (disposed || token !== generation) return;
      clearList();
      renderStatus("displayUnavailable");
    }
  }
  rescan.addEventListener("click", async () => {
    if (disposed || requesting) return;
    requesting = true;
    const token = ++generation;
    rescan.setAttribute("aria-disabled", "true");
    clearList();
    renderStatus("displayScanning");
    try {
      // Queues passive discovery. The discovery-changed event refreshes results.
      await invoke("rescan_external_displays");
    } catch {
      if (!disposed && token === generation) renderStatus("displayUnavailable");
    } finally {
      requesting = false;
      if (!disposed) rescan.removeAttribute("aria-disabled");
    }
  });
  renderStatus("displayScanning");
  void refresh();
  return {refresh, dispose() { disposed = true; generation += 1; }};
}
