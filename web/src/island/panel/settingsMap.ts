import type { PostResult } from "../../pc/api";
import type { BhaiEnergy, PcState, RotatingLine } from "../../pc/types";

export const ENERGY_OPTIONS: { value: BhaiEnergy; label: string }[] = [
  { value: "lively", label: "Lively" },
  { value: "calm", label: "Calm" },
  { value: "still", label: "Still" },
];

export const ROTATING_OPTIONS: { key: keyof RotatingLine; label: string }[] = [
  { key: "lastItem", label: "Last item" },
  { key: "phonesHere", label: "Phones here" },
  { key: "tips", label: "Tips" },
  { key: "today", label: "Today" },
];

export const isEnergy = (value: string): value is BhaiEnergy => ENERGY_OPTIONS.some((o) => o.value === value);

export const showBhaiPatch = (showBhai: boolean) => ({ showBhai });
export const energyPatch = (bhaiEnergy: BhaiEnergy) => ({ bhaiEnergy });
export const rotatingPatch = (key: keyof RotatingLine, on: boolean) => ({ rotatingLine: { [key]: on } });

export const settingError = (
  fromPc: PcState["settingErrors"],
  field: "startWithWindows" | "explorerMenu",
  local: string,
): string => fromPc[field] ?? local;

export const PUBLIC_SHARING_LINE =
  "Sharing on a Public network, as you chose. Set this network to Private in Windows Settings when you can.";

export const offersPublicChoice = (o: TurnOnOutcome | null): boolean => o?.kind === "public";

export type TurnOnOutcome = { kind: "done" } | { kind: "public"; line: string } | { kind: "failed"; line: string };

export function turnOnOutcome(r: PostResult): TurnOnOutcome {
  if (r.ok) return { kind: "done" };
  return { kind: r.status === 409 ? "public" : "failed", line: r.error };
}
