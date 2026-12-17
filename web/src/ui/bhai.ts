export const BHAI_STATES = [
  "rest",
  "blink",
  "glance",
  "listening",
  "busy",
  "surprised",
  "happy",
  "wink",
  "worried",
  "sleepy",
] as const;

export type BhaiState = (typeof BHAI_STATES)[number];
export type BhaiEnergy = "lively" | "calm" | "still";
export type BhaiGlow = "electric" | "ok" | "bad" | "dim";

export const REACTION_HOLD_MS = 1200;
export const DAY_MS = 24 * 60 * 60 * 1000;
export const BLINK_MIN_MS = 4000;
export const BLINK_MAX_MS = 9000;

export const BHAI_GLOW: Record<BhaiState, BhaiGlow> = {
  rest: "electric",
  blink: "electric",
  glance: "electric",
  listening: "electric",
  busy: "electric",
  surprised: "electric",
  happy: "ok",
  wink: "ok",
  worried: "bad",
  sleepy: "dim",
};

export const BHAI_LABEL: Record<BhaiState, string> = {
  rest: "Rest",
  blink: "Blink",
  glance: "Glance",
  listening: "Listening",
  busy: "Busy",
  surprised: "Surprised",
  happy: "Happy",
  wink: "Wink",
  worried: "Worried",
  sleepy: "Sleepy",
};

export interface BhaiFlags {
  error?: boolean;
  surprised?: boolean;
  busy?: boolean;
  happy?: boolean;
  wink?: boolean;
  glance?: boolean;
  listening?: boolean;
  phoneConnected: boolean;
  sharingOn: boolean;
}

export function resolveBhai(flags: BhaiFlags): BhaiState {
  if (flags.error) return "worried";
  if (flags.surprised) return "surprised";
  if (flags.busy) return "busy";
  if (flags.wink) return "wink";
  if (flags.happy) return "happy";
  if (flags.glance) return "glance";
  if (flags.listening) return "listening";
  return flags.phoneConnected && flags.sharingOn ? "rest" : "sleepy";
}

export function nextBlinkDelay(random: () => number): number {
  return BLINK_MIN_MS + random() * (BLINK_MAX_MS - BLINK_MIN_MS);
}

export function mayWink(lastWinkAt: number | null, previousReaction: BhaiState | null, now: number): boolean {
  if (previousReaction === "wink") return false;
  return lastWinkAt === null || now - lastWinkAt >= DAY_MS;
}

export function applyEnergy(state: BhaiState, energy: BhaiEnergy, reducedMotion: boolean): BhaiState {
  const level: BhaiEnergy = reducedMotion ? "still" : energy;
  if (level === "lively") return state;
  if (state === "glance") return "rest";
  if (state === "wink") return "happy";
  if (state === "blink" && level === "still") return "rest";
  return state;
}

export function shouldBlink(state: BhaiState, energy: BhaiEnergy, reducedMotion: boolean): boolean {
  return state === "rest" && !reducedMotion && energy !== "still";
}
