import type { ReactNode } from "react";
import styles from "./Chip.module.css";

export type ChipTone = "live" | "ok" | "warn" | "bad" | "neutral" | "away";

export function Chip({ tone, dot = false, children }: { tone: ChipTone; dot?: boolean; children: ReactNode }) {
  return (
    <span data-ui="chip" data-tone={tone} className={styles.chip}>
      {dot && <i className={styles.dot} aria-hidden="true" />}
      {children}
    </span>
  );
}
