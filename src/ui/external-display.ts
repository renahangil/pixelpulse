import { invoke } from "@tauri-apps/api/core";
import { t, type TextKey } from "./i18n";
import { candidatePort, canVerify, discoveryState, verificationHint, verificationMessage, type Candidate, type DiscoverySnapshot } from "./external-display-model";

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

  const choices = document.createElement("fieldset");
  choices.className = "external-display-choices";
  choices.hidden = true;
  const legend = document.createElement("legend");
  legend.textContent = t("displaySelect");
  const list = document.createElement("ul");
  list.className = "external-display-list";
  const consentLabel = document.createElement("label");
  consentLabel.className = "external-display-consent";
  const consent = document.createElement("input");
  consent.type = "checkbox";
  consent.id = "external-display-consent";
  const consentText = document.createElement("span");
  consentText.textContent = t("displayConsent");
  consentLabel.append(consent, consentText);
  const verify = document.createElement("button");
  verify.type = "button";
  verify.id = "external-display-verify";
  verify.textContent = t("displayVerify");
  const hint = document.createElement("p");
  hint.id = "external-display-hint";
  const result = document.createElement("p");
  result.id = "external-display-result";
  result.setAttribute("role", "status");
  result.setAttribute("aria-atomic", "true");
  verify.setAttribute("aria-describedby", `${hint.id} ${result.id}`);
  choices.append(legend, list, consentLabel, verify, hint);
  panel.append(explanation, rescan, status, choices, result);

  let disposed = false;
  let generation = 0;
  let requesting = false;
  let verifying = false;
  let snapshot: DiscoverySnapshot | undefined;
  let selected: Candidate | undefined;
  let blockedRevision: number | undefined;

  function renderStatus(key: TextKey): void {
    if (status.textContent !== t(key)) status.textContent = t(key);
  }
  function updateControls(): void {
    consent.disabled = !selected || verifying;
    const busy = verifying || requesting;
    // Keep the button focusable, but reject activation until all prerequisites hold.
    verify.setAttribute("aria-disabled", String(!canVerify(snapshot, selected, consent.checked, busy)));
    const guidance = t(verificationHint(snapshot, selected, consent.checked, busy));
    if (hint.textContent !== guidance) hint.textContent = guidance;
    for (const radio of list.querySelectorAll<HTMLInputElement>("input")) radio.disabled = verifying;
    rescan.setAttribute("aria-disabled", String(requesting || verifying));
  }
  function clearList(): void {
    // Keep focus reachable if a hot-plug removed the focused candidate/control.
    if (choices.contains(document.activeElement)) rescan.focus();
    list.replaceChildren();
    choices.hidden = true;
    selected = undefined;
    consent.checked = false;
    snapshot = undefined;
    updateControls();
  }
  function showCandidates(current: DiscoverySnapshot): void {
    snapshot = current;
    for (const [index, candidate] of current.candidates.entries()) {
      const row = document.createElement("li");
      const label = document.createElement("label");
      label.className = "external-display-option";
      const radio = document.createElement("input");
      radio.type = "radio";
      radio.name = "external-display-candidate";
      const port = document.createElement("strong");
      port.textContent = candidatePort(candidate) ?? t("displayPortUnknown");
      const detail = document.createElement("span");
      detail.textContent = t("displayCandidate");
      const copy = document.createElement("span");
      copy.append(port, detail);
      // Index differentiates duplicate/missing port labels without exposing the interface ID.
      radio.value = String(index);
      radio.addEventListener("change", () => {
        if (!radio.checked || verifying) return;
        selected = candidate;
        consent.checked = false;
        result.textContent = "";
        updateControls();
      });
      label.append(radio, copy);
      row.append(label);
      list.append(row);
    }
    choices.hidden = false;
    updateControls();
  }
  async function refresh(): Promise<void> {
    if (disposed) return;
    const token = ++generation;
    try {
      const current = await invoke<DiscoverySnapshot>("get_external_displays");
      if (disposed || token !== generation) return;
      if (blockedRevision !== undefined && current.revision <= blockedRevision) return;
      blockedRevision = undefined;
      const state = discoveryState(current);
      renderStatus(state);
      if (snapshot?.revision === current.revision && state === "displayCandidates") return;
      if (snapshot && (verifying || result.textContent)) result.textContent = t("displayStale");
      clearList();
      if (state === "displayCandidates") showCandidates(current);
    } catch {
      if (disposed || token !== generation) return;
      clearList();
      renderStatus("displayUnavailable");
      if (verifying || result.textContent) result.textContent = t("displayStale");
    }
  }
  consent.addEventListener("change", updateControls);
  verify.addEventListener("click", async () => {
    if (disposed || !snapshot || !selected || !canVerify(snapshot, selected, consent.checked, verifying || requesting)) return;
    const { revision } = snapshot;
    const candidate = selected;
    verifying = true;
    consent.checked = false; // one attempt only, even after failure
    updateControls();
    result.textContent = t("displayVerifying");
    try {
      const outcome = await invoke<string>("verify_external_display", {
        revision, interfaceId: candidate.interface_id, explicitlyApproved: true,
      });
      if (!disposed) result.textContent = t(snapshot?.revision === revision ? verificationMessage(outcome) : "displayStale");
    } catch {
      if (!disposed) result.textContent = t(snapshot?.revision === revision ? "displayVerifyUnavailable" : "displayStale");
    } finally {
      verifying = false;
      if (!disposed) updateControls();
    }
  });
  rescan.addEventListener("click", async () => {
    if (disposed || requesting || verifying) return;
    requesting = true;
    const token = ++generation;
    blockedRevision = snapshot?.revision;
    clearList();
    result.textContent = "";
    renderStatus("displayScanning");
    try {
      // Queues passive discovery. The discovery-changed event refreshes results.
      await invoke("rescan_external_displays");
    } catch {
      if (!disposed && token === generation) {
        blockedRevision = undefined;
        renderStatus("displayUnavailable");
      }
    } finally {
      requesting = false;
      if (!disposed) updateControls();
    }
  });
  renderStatus("displayScanning");
  updateControls();
  void refresh();
  return {refresh, dispose() { disposed = true; generation += 1; }};
}
