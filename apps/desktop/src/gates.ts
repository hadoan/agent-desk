import type { Flow } from "./generated";

// A blocked graph preserves the last ready step for historical evidence.
// It cannot accept a decision until the underlying evidence is valid.
export function reviewGates(flow: Flow) {
  return flow.status === "active" && !flow.blocked
    ? flow.steps.filter((step) => step.gate && step.status === "ready")
    : [];
}
