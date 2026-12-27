import { invoke } from "@tauri-apps/api/core";
import { t, type TextKey } from "./i18n";
import { candidatePort, canVerify, discoveryState, verificationHint, verificationMessage, type Candidate, type DiscoverySnapshot, type PairingDecision, type PairingView } from "./external-display-model";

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
  const pairing = document.createElement("fieldset");
  pairing.className = "external-display-choices";
  const pairingLegend = document.createElement("legend");
  pairingLegend.textContent = t("displayPairing");
  const pairingStatus = document.createElement("p");
  pairingStatus.setAttribute("role", "status");
  pairingStatus.setAttribute("aria-atomic", "true");
  const forget = document.createElement("button");
  forget.type = "button";
  forget.textContent = t("displayForget");
  const offer = document.createElement("fieldset");
  offer.className = "external-display-choices";
  offer.hidden = true;
  const offerLegend = document.createElement("legend");
  offerLegend.textContent = t("displayPairingPrompt");
  const offerNote = document.createElement("p");
  const actions = document.createElement("div");
  actions.className = "external-display-pairing-actions";
  const buttons = ([
    ["always-use", "displayAlwaysUse"],
    ["use-once", "displayUseOnce"],
    ["not-now", "displayNotNow"],
  ] as const).map(([decision, key]) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = t(key);
    button.addEventListener("click", () => void decide(decision));
    actions.append(button);
    return button;
  });
  offer.append(offerLegend, offerNote, actions);
  pairing.append(pairingLegend, pairingStatus, forget);
  panel.append(explanation, rescan, status, choices, result, offer, pairing);

  let disposed = false;
  let generation = 0;
  let requesting = false;
  let verifying = false;
  let snapshot: DiscoverySnapshot | undefined;
  let selected: Candidate | undefined;
  let blockedRevision: number | undefined;
  let policy: PairingView | undefined;
  let editing = false;

  function renderStatus(key: TextKey): void {
    if (status.textContent !== t(key)) status.textContent = t(key);
  }
  function updateControls(): void {
    const busy = verifying || requesting || editing || policy?.status === "checking";
    consent.disabled = !selected || busy;
    for (const button of buttons) button.disabled = busy;
    forget.disabled = editing || verifying || requesting;
    // Keep the button focusable, but reject activation until all prerequisites hold.
    verify.setAttribute("aria-disabled", String(!canVerify(snapshot, selected, consent.checked, busy)));
    const guidance = t(verificationHint(snapshot, selected, consent.checked, busy));
    if (hint.textContent !== guidance) hint.textContent = guidance;
    for (const radio of list.querySelectorAll<HTMLInputElement>("input")) radio.disabled = busy;
    rescan.setAttribute("aria-disabled", String(requesting || verifying || editing));
  }
  function renderPairing(current: PairingView | undefined): void {
    policy = current;
    const mode = current?.mode === "always-use" ? t("displayAlwaysUse") : t("displayUseOnce");
    const labels = {
      none: "displayPairingNone", offline: "displayPairingOffline",
      checking: "displayPairingChecking", available: "displayPairingAvailable",
      unverified: "displayPairingUnverified",
    } as const;
    const message = current && current.mode !== "none" ?
      [mode, t(labels[current.status]), current.port].filter(Boolean).join(" — ") : t("displayPairingNone");
    if (pairingStatus.textContent !== message) pairingStatus.textContent = message;
    if (forget === document.activeElement && (!current || current.mode === "none")) rescan.focus();
    forget.hidden = !current || current.mode === "none";
    const hasOffer = current?.pending_receipt != null;
    if (!hasOffer && offer.contains(document.activeElement)) rescan.focus();
    offer.hidden = !hasOffer;
    offerNote.textContent = [t("displayPairingNote"), current?.pending_port].filter(Boolean).join(" — ");
    updateControls();
  }
  async function decide(decision: PairingDecision): Promise<void> {
    const receipt = policy?.pending_receipt;
    if (disposed || editing || verifying || requesting || receipt == null || policy?.status === "checking") return;
    editing = true;
    updateControls();
    try {
      await invoke("set_external_pairing", { receipt, decision });
      if (disposed) return;
      selected = undefined;
      consent.checked = false;
      for (const radio of list.querySelectorAll<HTMLInputElement>("input")) radio.checked = false;
      if (decision === "not-now") result.textContent = t("displayPairingDeferred");
      await refresh();
    } catch {
      if (!disposed) {
        result.textContent = t("displayPairingFailed");
        await refresh();
      }
    } finally {
      editing = false;
      if (!disposed) updateControls();
    }
  }
  forget.addEventListener("click", async () => {
    if (disposed || editing || verifying || requesting || !policy || policy.mode === "none") return;
    editing = true;
    updateControls();
    try {
      await invoke("forget_external_pairing");
      if (!disposed) {
        selected = undefined;
        consent.checked = false;
        for (const radio of list.querySelectorAll<HTMLInputElement>("input")) radio.checked = false;
        result.textContent = t("displayPairingForgotten");
        await refresh();
      }
    } catch {
      if (!disposed) result.textContent = t("displayPairingFailed");
    } finally {
      editing = false;
      if (!disposed) updateControls();
    }
  });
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
      renderPairing(current.pairing);
      if (snapshot?.revision === current.revision && state === "displayCandidates") return;
      if (snapshot && (verifying || result.textContent)) result.textContent = t("displayStale");
      clearList();
      if (state === "displayCandidates") showCandidates(current);
    } catch {
      if (disposed || token !== generation) return;
      clearList();
      renderPairing(undefined);
      renderStatus("displayUnavailable");
      if (verifying || result.textContent) result.textContent = t("displayStale");
    }
  }
  consent.addEventListener("change", updateControls);
  verify.addEventListener("click", async () => {
    if (disposed || !snapshot || !selected || !canVerify(snapshot, selected, consent.checked, verifying || requesting || editing || policy?.status === "checking")) return;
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
      if (!disposed) {
        result.textContent = t(snapshot?.revision === revision ? verificationMessage(outcome) : "displayStale");
        await refresh();
      }
    } catch {
      if (!disposed) result.textContent = t(snapshot?.revision === revision ? "displayVerifyUnavailable" : "displayStale");
    } finally {
      verifying = false;
      if (!disposed) updateControls();
    }
  });
  rescan.addEventListener("click", async () => {
    if (disposed || requesting || verifying || editing) return;
    requesting = true;
    const token = ++generation;
    blockedRevision = snapshot?.revision;
    clearList();
    renderPairing(undefined);
    result.textContent = "";
    renderStatus("displayScanning");
    try {
      // Queues discovery and revalidation only for an already approved device.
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
  renderPairing(undefined);
  updateControls();
  void refresh();
  return {refresh, dispose() { disposed = true; generation += 1; }};
}
