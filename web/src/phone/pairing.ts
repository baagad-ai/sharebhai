export type PairState =
  | { phase: "scan"; reason?: string }
  | { phase: "requesting" }
  | { phase: "waiting"; code: string }
  | { phase: "connecting" }
  | { phase: "connected"; name: string }
  | { phase: "reconnecting" };

export type PairAction =
  | { type: "need-scan"; reason?: string }
  | { type: "requesting" }
  | { type: "waiting"; code: string }
  | { type: "connecting" }
  | { type: "ready"; name: string }
  | { type: "renamed"; name: string }
  | { type: "dropped" };

export const initialPairState: PairState = { phase: "scan" };

export function pairReducer(state: PairState, action: PairAction): PairState {
  switch (action.type) {
    case "need-scan":
      return { phase: "scan", reason: action.reason };
    case "requesting":
      return { phase: "requesting" };
    case "waiting":
      return { phase: "waiting", code: action.code };
    case "connecting":
      return state.phase === "reconnecting" ? state : { phase: "connecting" };
    case "ready":
      return { phase: "connected", name: action.name };
    case "renamed":
      return state.phase === "connected" ? { phase: "connected", name: action.name } : state;
    case "dropped":
      // A drop only matters once we had, or were getting, a live socket.
      return state.phase === "connected" || state.phase === "connecting"
        ? { phase: "reconnecting" }
        : state;
  }
}

const POLL_STEPS_MS = [1000, 1500, 2000, 4000];

export function pollDelay(attempt: number): number {
  return POLL_STEPS_MS[Math.min(attempt, POLL_STEPS_MS.length - 1)];
}

export function statusLabel(state: PairState): string {
  switch (state.phase) {
    case "scan":
      return "Scan on your PC";
    case "requesting":
    case "waiting":
      return "Waiting for your PC";
    case "connecting":
      return "Connecting";
    case "connected":
      return `Connected as ${state.name}`;
    case "reconnecting":
      return "Disconnected. Reconnecting";
  }
}

export function canSend(state: PairState): boolean {
  return state.phase === "connected";
}

const REDUCED_ANDROID_MODEL = "K";

/** A friendly device name from the user agent. Chrome's reduced agent hides the model as "K". */
export function deviceNameFromAgent(ua: string): string {
  const m = /Android[^;]*;\s*([^;)]+?)(?:\s+Build|\))/.exec(ua);
  if (m) {
    const model = m[1].trim();
    return model === REDUCED_ANDROID_MODEL ? "Android phone" : model;
  }
  if (/iPhone/.test(ua)) return "iPhone";
  if (/iPad/.test(ua)) return "iPad";
  return "Phone";
}

export interface ModelSource {
  getHighEntropyValues(hints: string[]): Promise<{ model?: string }>;
}

/** The real device model, when the browser will say so (secure pages only). */
export async function realModel(data: ModelSource | undefined, secure: boolean): Promise<string | null> {
  if (!secure || !data?.getHighEntropyValues) return null;
  try {
    const model = ((await data.getHighEntropyValues(["model"])).model ?? "").trim();
    return model && model !== REDUCED_ANDROID_MODEL ? model : null;
  } catch {
    return null;
  }
}
