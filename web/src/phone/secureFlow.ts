import type { Platform } from "./secureApi";

export type Step = "intro" | "check" | "install" | "open";

export interface FlowState {
  step: Step;
  platform: Platform;
  fingerprint: string;
  stopped?: true;
}

export type FlowAction = { type: "goto"; step: Step } | { type: "platform"; platform: Platform } | { type: "differ" };

export interface FlowStore {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export const FLOW_KEY = "ps_secure_flow";
export const SECURED_KEY = "ps_secured";
export const FLOW_MAX_AGE_MS = 3 * 24 * 60 * 60 * 1000;
const CLOCK_SKEW_MS = 60_000;
const TRUST_TIMEOUT_MS = 4000;

const STEPS: readonly Step[] = ["check", "install", "open"];
const PLATFORMS: readonly Platform[] = ["android", "ios", "other"];

export function flowReducer(state: FlowState, action: FlowAction): FlowState {
  switch (action.type) {
    case "goto":
      return { ...state, step: action.step, stopped: undefined };
    case "platform":
      return { ...state, platform: action.platform };
    case "differ":
      return { ...state, stopped: true };
  }
}

function attempt<T>(fn: () => T): T | undefined {
  try {
    return fn();
  } catch {
    return undefined;
  }
}

export function clearFlow(store: FlowStore): void {
  attempt(() => store.removeItem(FLOW_KEY));
}

export function saveFlow(store: FlowStore, state: FlowState, now: number): void {
  if (state.step === "intro" || state.stopped) return clearFlow(store);
  attempt(() => store.setItem(FLOW_KEY, JSON.stringify({ v: 1, step: state.step, platform: state.platform, fingerprint: state.fingerprint, at: now })));
}

function isRecord(x: unknown): x is Record<string, unknown> {
  return typeof x === "object" && x !== null && !Array.isArray(x);
}

export function loadFlow(store: FlowStore, fingerprint: string, now: number): FlowState | null {
  const raw = attempt(() => store.getItem(FLOW_KEY));
  if (raw == null) return null;
  const parsed = attempt(() => JSON.parse(raw) as unknown);
  const ok =
    isRecord(parsed) &&
    parsed.v === 1 &&
    typeof parsed.step === "string" &&
    (STEPS as readonly string[]).includes(parsed.step) &&
    typeof parsed.platform === "string" &&
    (PLATFORMS as readonly string[]).includes(parsed.platform) &&
    typeof parsed.fingerprint === "string" &&
    parsed.fingerprint === fingerprint &&
    typeof parsed.at === "number" &&
    Number.isFinite(parsed.at) &&
    parsed.at <= now + CLOCK_SKEW_MS &&
    now - parsed.at <= FLOW_MAX_AGE_MS;
  if (!ok) {
    clearFlow(store);
    return null;
  }
  return { step: parsed.step as Step, platform: parsed.platform as Platform, fingerprint: parsed.fingerprint as string };
}

export const tabStore: FlowStore = {
  getItem: (k) => sessionStorage.getItem(k),
  setItem: (k, v) => sessionStorage.setItem(k, v),
  removeItem: (k) => sessionStorage.removeItem(k),
};

export const SECURE_DONE_KEY = "ps_secure_done";

export function markSecureDone(store: FlowStore): void {
  attempt(() => store.setItem(SECURE_DONE_KEY, "1"));
}

export function secureDonePending(store: FlowStore): boolean {
  return attempt(() => store.getItem(SECURE_DONE_KEY)) === "1";
}

export function clearSecureDone(store: FlowStore): void {
  attempt(() => store.removeItem(SECURE_DONE_KEY));
}

export function markSecured(store: FlowStore, now: number): void {
  attempt(() => store.setItem(SECURED_KEY, JSON.stringify({ v: 1, at: now })));
}

export function wasSecured(store: FlowStore): boolean {
  const raw = attempt(() => store.getItem(SECURED_KEY));
  if (raw == null) return false;
  const parsed = attempt(() => JSON.parse(raw) as unknown);
  return isRecord(parsed) && parsed.v === 1 && typeof parsed.at === "number" && Number.isFinite(parsed.at);
}

type Fetcher = (url: string, init: RequestInit) => Promise<unknown>;

export async function checkTrust(httpsUrl: string, fetcher: Fetcher = (u, i) => fetch(u, i)): Promise<boolean> {
  const url = attempt(() => new URL(httpsUrl));
  if (!url || url.protocol !== "https:") return false;
  try {
    await fetcher(`${url.origin}/api/health`, { mode: "no-cors", cache: "no-store", signal: AbortSignal.timeout(TRUST_TIMEOUT_MS) });
    return true;
  } catch {
    return false;
  }
}

export function welcomeBack(step: Exclude<Step, "intro">): string {
  switch (step) {
    case "check":
      return "Welcome back. Compare the fingerprint with your PC, then tap They match.";
    case "install":
      return "Welcome back. If you already installed the certificate, tap I installed it. If not, download it again and finish in Settings.";
    case "open":
      return "Welcome back. Checking whether this phone trusts your PC now. When it does, open the secure address.";
  }
}
