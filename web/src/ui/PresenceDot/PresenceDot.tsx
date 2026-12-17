import styles from "./PresenceDot.module.css";

export type Presence = "here" | "away" | "busy" | "none";

export function PresenceDot({ state, label }: { state: Presence; label?: string }) {
  return (
    <i
      data-ui="presence-dot"
      data-state={state}
      className={styles.dot}
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    />
  );
}
