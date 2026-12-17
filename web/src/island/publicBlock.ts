import type { PcState } from "../pc/types";

export const isPublicBlocked = (pc: Pick<PcState, "lan"> | null | undefined): boolean =>
  !!pc && !pc.lan.open && pc.lan.publicBlocked;

export const PUBLIC_CAPSULE = "Public Wi-Fi blocks phones";
export const PUBLIC_TITLE = "Phones can't reach this PC";
export const PUBLIC_BODY = "This Wi-Fi is set to Public.";
export const PUBLIC_ASKS = "Windows asks for your permission once.";
export const PUBLIC_RISK = "Others on this Wi-Fi can find this PC. New phones still need your OK here.";

export type PresenceState = "here" | "away" | "blocked";

export function presenceOf(connected: boolean | undefined, blocked: boolean): { state: PresenceState; label: string } {
  if (connected) return { state: "here", label: "Here now" };
  return blocked ? { state: "blocked", label: "Can't connect" } : { state: "away", label: "Away" };
}
