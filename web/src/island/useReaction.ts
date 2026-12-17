import { useEffect, useRef, useState } from "react";
import type { PairedDevice, SendOutcome } from "../pc/types";
import { REACTION_HOLD_MS, type BhaiState } from "../ui";
import { pairedReaction, sendReaction, type Reaction } from "./capsuleView";

export interface ReactionSource {
  loaded: boolean;
  devices: PairedDevice[];
  outcome: SendOutcome;
  lastWinkAt: number;
  onWink: (at: number) => void;
}

export function useReaction(src: ReactionSource): Reaction | null {
  const [reaction, setReaction] = useState<Reaction | null>(null);
  const known = useRef<Set<string> | null>(null);
  const seen = useRef<number | null>(null);
  const previous = useRef<BhaiState | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const latest = useRef(src);
  latest.current = src;

  const fire = (r: Reaction) => {
    previous.current = r.state;
    if (r.state === "wink") latest.current.onWink(Date.now());
    setReaction(r);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setReaction(null), REACTION_HOLD_MS);
  };

  useEffect(() => {
    if (!src.loaded) return;
    const ids = new Set(src.devices.map((d) => d.id));
    if (known.current === null) {
      known.current = ids;
      return;
    }
    const r = pairedReaction(known.current, src.devices, src.lastWinkAt, previous.current, Date.now());
    known.current = ids;
    if (r) fire(r);
  }, [src.devices, src.loaded]);

  useEffect(() => {
    if (!src.loaded) return;
    if (seen.current === null) {
      seen.current = src.outcome.id;
      return;
    }
    const r = sendReaction(src.outcome, seen.current);
    seen.current = Math.max(seen.current, src.outcome.id);
    if (r) fire(r);
  }, [src.outcome.id, src.loaded]);

  useEffect(() => () => clearTimeout(timer.current), []);
  return reaction;
}
