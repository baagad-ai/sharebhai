import styles from "./Progress.module.css";

export function Progress({ value, label, size = "bar" }: { value: number; label: string; size?: "hair" | "bar" }) {
  const pct = Math.max(0, Math.min(100, Math.round(value)));
  return (
    <span
      data-ui="progress"
      data-size={size}
      className={styles.track}
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={pct}
      aria-label={label}
    >
      <i className={styles.fill} style={{ transform: `scaleX(${pct / 100})` }} />
    </span>
  );
}
