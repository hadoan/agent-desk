import type { Snapshot } from "./api";
import type { Run } from "./generated";
export function runtimeName(runtime: string) {
  if (runtime === "codex") return "Codex CLI · ChatGPT";
  return runtime === "claude" ? "Claude Code" : runtime;
}

export function runStatus(r: Run) {
  return r.runtime === "codex" && r.status === "manual"
    ? "Awaiting send approval"
    : r.status;
}

// Use the historical transmission or completed attempt. A later change to
// the agent's connection must not relabel an earlier run.
export function runtimeOf(
  s: Snapshot,
  r: Run,
  attempt:
    NonNullable<Snapshot["attempts"]>[number] | null | undefined = undefined,
) {
  const provider = s.transmissions?.[r.id]?.provider;
  if (provider) return provider;
  const recorded =
    attempt === undefined
      ? s.attempts?.find((a) => a.run === r.id && a.number === r.attempt)
      : attempt;
  return recorded?.runtime?.split(" / ")[0] ?? r.runtime;
}

export function feeLabel(runtime?: string) {
  const provider = runtime?.split(" / ")[0];
  if (
    provider === "wasm-v1" ||
    provider === "demo" ||
    provider?.startsWith("demo-")
  )
    return "No provider fee";
  if (provider === "manual") return "Manual handoff";
  if (provider === "codex") return "ChatGPT plan limits apply";
  return "Cost unknown";
}

export function costFor(
  t: (s: string) => string,
  runtime?: string,
  cost?: string | null,
) {
  if (cost != null && cost !== "") return t("Recorded cost") + " · " + cost;
  return t(feeLabel(runtime));
}
