import styles from "./Fingerprint.module.css";

export function BigCode({ value, label }: { value: string; label: string }) {
  return (
    <div data-ui="bigcode" role="group" aria-label={label} className={styles.big}>
      <span aria-hidden="true">{value}</span>
      <span className="sr-only">{value.split("").join(" ")}</span>
    </div>
  );
}
