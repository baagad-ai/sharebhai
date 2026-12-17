import type { ReactNode } from "react";
import { BHAI_LABEL, Bhai, type BhaiState } from "../ui";

export function CapsuleLine({
  state,
  line,
  em,
  dim = false,
  size = 44,
}: {
  state: BhaiState;
  line: string;
  em?: string;
  dim?: boolean;
  size?: number;
}) {
  return (
    <div className="fr-capsule" data-ui="capsule-art" aria-hidden="true">
      <Bhai state={state} size={size} />
      <span className="fr-capsule-line" data-dim={dim || undefined}>
        {line}
        {em && <em> · {em}</em>}
      </span>
    </div>
  );
}

export function DemoPhone({ on = true, size = "small", children }: { on?: boolean; size?: "small" | "tall" | "mid" | "big" | "huge"; children: ReactNode }) {
  return (
    <span className="fr-phone" data-on={on || undefined} data-size={size} aria-hidden="true">
      {children}
    </span>
  );
}

export function DemoPc({ children }: { children: ReactNode }) {
  return (
    <span className="fr-pc" aria-hidden="true">
      {children}
    </span>
  );
}

export function Pulse() {
  return <span className="fr-pulse" aria-hidden="true" />;
}

export function BhaiFace({ state, size }: { state: BhaiState; size: number }) {
  return <Bhai state={state} size={size} label={BHAI_LABEL[state]} />;
}
