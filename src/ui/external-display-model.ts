export interface Candidate { interface_id: string; port_name: string | null }
export type PairingDecision = "always-use" | "use-once" | "not-now";
export interface PairingView {
  mode: "none" | "always-use" | "use-once";
  status: "none" | "offline" | "checking" | "available" | "unverified";
  pending_receipt: number | null;
  pending_port: string | null;
  port: string | null;
}

export interface TelemetryView {
  state: "idle" | "starting" | "sharing" | "stopping" | "stopped" | "failed" | "unsupported";
  eligible: boolean;
}

export function telemetryActive(view: TelemetryView | undefined): boolean {
  return view?.state === "starting" || view?.state === "sharing" || view?.state === "stopping";
}

export function canStartTelemetry(view: TelemetryView | undefined, consent: boolean, busy: boolean): boolean {
  return !!view?.eligible && view.state !== "unsupported" && !telemetryActive(view) && consent && !busy;
}

export interface DiscoverySnapshot {
  revision: number;
  ready: boolean;
  available: boolean;
  candidates: Candidate[];
  pairing?: PairingView;
  telemetry?: TelemetryView;
}

// Only display validated port labels; interface identifiers remain internal.
export function candidatePort(candidate: Candidate): string | null {
  return typeof candidate.port_name === "string" && /^COM[1-9][0-9]*$/i.test(candidate.port_name)
    ? candidate.port_name.toUpperCase() : null;
}

export function discoveryState(snapshot: DiscoverySnapshot): "displayScanning" | "displayUnavailable" | "displayEmpty" | "displayCandidates" {
  if (!snapshot.ready) return "displayScanning";
  if (!snapshot.available) return "displayUnavailable";
  return snapshot.candidates.length === 0 ? "displayEmpty" : "displayCandidates";
}

export function canVerify(snapshot: DiscoverySnapshot | undefined, candidate: Candidate | undefined, consent: boolean, busy: boolean): boolean {
  return !!snapshot?.ready && snapshot.available && !!candidate &&
    snapshot.candidates.includes(candidate) && consent && !busy;
}

// Explain the same eligibility gate in text without granting additional consent.
export function verificationHint(snapshot: DiscoverySnapshot | undefined, candidate: Candidate | undefined, consent: boolean, busy: boolean) {
  if (busy) return "displayHintBusy";
  if (!canVerify(snapshot, candidate, true, false)) return "displayHintSelect";
  return consent ? "displayHintReady" : "displayHintAuthorize";
}

export function verificationMessage(result: unknown) {
  switch (result) {
    case "compatible": return "displayCompatible";
    case "denied": return "displayDenied";
    case "busy": return "displayBusy";
    case "stale": return "displayStale";
    case "disconnected": return "displayDisconnected";
    case "timeout": return "displayTimeout";
    case "incompatible": return "displayIncompatible";
    default: return "displayVerifyUnavailable";
  }
}
