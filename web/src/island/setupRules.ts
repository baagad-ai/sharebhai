// Pure rules for the first run and for adding a phone. No React, no network.
import type { PcState } from "../pc/types";

export type FwState = "allowed" | "blocked" | "pending" | "unknown";
export type NetworkKind = "private" | "public" | "domain" | "unknown";
export interface Firewall {
  state: FwState;
  network: NetworkKind;
  publicAllowed: boolean;
}

/**
 * The setup runs once: nothing was finished or skipped yet, no phone is
 * paired, and it was not closed in this session.
 */
export function shouldRunSetup(
  pc: Pick<PcState, "setupDone" | "devices"> | null,
  dismissed: boolean,
): boolean {
  return !!pc && !pc.setupDone && pc.devices.length === 0 && !dismissed;
}

export const publicBlocksQr = (network: NetworkKind | undefined, allowPublic: boolean) => network === "public" && !allowPublic;

export type FirewallView = "checking" | "skip" | "explain" | "public" | "waiting" | "allowed" | "blocked" | "failed";

/** Which version of the firewall step to show. */
export function firewallView(a: {
  /** Continue was pressed and the network address is open. */
  opened: boolean;
  asked: boolean;
  error: string | null;
  fw: Firewall | null;
  /** The person agreed to share on a Public network. */
  allowPublic: boolean;
}): FirewallView {
  if (a.error) return "failed";
  if (!a.opened) {
    if (!a.fw) return a.asked ? "explain" : "checking";
    if (publicBlocksQr(a.fw.network, a.allowPublic || a.fw.publicAllowed)) return "public";
    if (a.fw.state === "allowed") return "skip";
    if (a.fw.state === "blocked") return "blocked";
    return "explain";
  }
  if (a.fw?.state === "allowed") return "allowed";
  if (a.fw?.state === "blocked") return "blocked";
  // Pending (no answer yet) or unknown (could not read): keep waiting, with a way out.
  return "waiting";
}

/** The line under the Public step's buttons, so Check again visibly does something. */
export function publicCheckLine(a: { busy: boolean; checked: boolean; failed: boolean }): string {
  if (a.busy) return "Checking your network.";
  if (!a.checked) return "";
  if (a.failed) return "Could not read the network from Windows. Check again in a moment.";
  return "Still set to Public. Choose Make this network Private.";
}

export const BLOCKED_STEPS = [
  ["Open ", "Allowed apps", "."],
  ["Choose ", "Change settings", "."],
  ["Tick ", "Private", " next to sharebhai, then OK."],
] as const;

export type ElevateResult = "done" | "declined" | "failed";
export interface Fix {
  busy: boolean;
  result: ElevateResult | null;
}

export function fixLine(kind: "firewall" | "network", f: Fix): string {
  if (f.busy) return "Waiting for you to answer Windows.";
  if (f.result === "done") return "Done. Checking Windows.";
  if (f.result === "declined")
    return kind === "network"
      ? "Windows did not change the network. You can do it by hand below."
      : "Windows did not add the rule. You can do it by hand below.";
  if (f.result === "failed") return "Windows could not make the change. You can do it by hand below.";
  return "";
}

export const showsHandSteps = (f: Fix) => !f.busy && (f.result === "declined" || f.result === "failed");

export const PUBLIC_STEPS = [
  ["Open ", "Settings", ", then Network & internet."],
  ["Open this network's ", "properties", "."],
  ["Choose ", "Private network", "."],
] as const;

export function blockedCheckLine(a: { busy: boolean; checked: boolean; failed: boolean }): string {
  if (a.busy) return "Checking Windows.";
  if (!a.checked) return "";
  if (a.failed) return "Could not read the firewall from Windows. Check again in a moment.";
  return "Still blocked. Finish the steps above, then check again.";
}

export const SETUP_TOTAL = 3;

export function setupStepOf(step: string): { current: number; total: number } | null {
  if (step === "welcome") return { current: 1, total: SETUP_TOTAL };
  if (step.startsWith("fw-")) return { current: 2, total: SETUP_TOTAL };
  if (step === "qr" || step === "request") return { current: 3, total: SETUP_TOTAL };
  return null;
}

/** The phone that appeared since `baseline`, by name. */
export function connectedName(
  devices: { id: string; name: string }[],
  baseline: ReadonlySet<string>,
): string | null {
  const fresh = devices.filter((d) => !baseline.has(d.id));
  return fresh.length ? fresh[fresh.length - 1].name : null;
}

export const stepLabel = (n: number, total: number) => `Step ${n} of ${total}`;

export function firewallDelay(unchanged: number): number {
  if (unchanged < 5) return 1500;
  return unchanged < 11 ? 5000 : 15000;
}

export const qrExpired = (expiresAt: number, now: number) => expiresAt > 0 && now >= expiresAt;

/** The address shown under the QR: no scheme, no trailing slash. */
export const shortAddress = (lanUrl: string) => lanUrl.replace(/^https?:\/\//, "").replace(/\/$/, "");

export const WINDOW_AIR = 70;

export const fitsWindow = (contentHeight: number, windowHeight: number) => contentHeight <= windowHeight - WINDOW_AIR;
