export interface Candidate { interface_id: string; port_name: string | null }
export interface DiscoverySnapshot {
  revision: number;
  ready: boolean;
  available: boolean;
  candidates: Candidate[];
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
