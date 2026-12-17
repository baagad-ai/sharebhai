import { useId } from "react";
import styles from "./Segmented.module.css";

export interface SegmentOption {
  value: string;
  label: string;
}

export interface SegmentedProps {
  label: string;
  options: SegmentOption[];
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
  hideLabel?: boolean;
  size?: "compact" | "touch";
}

export function Segmented({ label, options, value, onChange, disabled = false, hideLabel = false, size = "compact" }: SegmentedProps) {
  const name = useId();
  return (
    <fieldset data-ui="segmented" data-size={size} className={styles.root} disabled={disabled}>
      <legend className={styles.legend} data-hidden={hideLabel || undefined}>{label}</legend>
      <div className={styles.seg}>
        {options.map((o) => (
          <label key={o.value} className={styles.opt}>
            <input
              type="radio"
              name={name}
              value={o.value}
              className={styles.input}
              checked={o.value === value}
              onChange={() => onChange(o.value)}
            />
            <span className={styles.face}>{o.label}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}
