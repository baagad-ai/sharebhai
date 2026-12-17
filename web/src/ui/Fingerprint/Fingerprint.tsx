import { groupFingerprint } from "./group";
import styles from "./Fingerprint.module.css";

export function Fingerprint({ value, size = "md" }: { value: string; size?: "md" | "lg" }) {
  const groups = groupFingerprint(value);
  return (
    <div data-ui="fingerprint" data-size={size} role="group" aria-label={`Fingerprint ${groups.join(" ")}`} className={styles.fp}>
      {groups.map((g, i) => (
        <span key={i} data-group className={styles.group}>
          {g}
        </span>
      ))}
    </div>
  );
}
