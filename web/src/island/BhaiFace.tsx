import type { BhaiEnergy } from "../pc/types";
import { Bhai, BHAI_LABEL, applyEnergy, type BhaiState } from "../ui";
import { useReducedMotion } from "./useReducedMotion";

export interface BhaiFaceProps {
  state: BhaiState;
  size: number;
  energy?: BhaiEnergy;
  show?: boolean;
}

export function BhaiFace({ state, size, energy = "calm", show = true }: BhaiFaceProps) {
  const reduced = useReducedMotion();
  if (!show) return null;
  const shown = applyEnergy(state, energy, reduced);
  return <Bhai state={shown} size={size} label={BHAI_LABEL[shown]} />;
}
