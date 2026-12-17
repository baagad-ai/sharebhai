import { useId } from "react";
import type { ReactNode } from "react";
import styles from "./Switch.module.css";

export interface SwitchProps {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  help?: string;
  busy?: boolean;
  disabled?: boolean;
  error?: string;
  errorIcon?: ReactNode;
  showState?: boolean;
  size?: "control" | "touch";
}

export function Switch({
  label,
  checked,
  onChange,
  help,
  busy = false,
  disabled = false,
  error,
  errorIcon,
  showState = false,
  size = "control",
}: SwitchProps) {
  const id = useId();
  const helpId = `${id}-help`;
  const errorId = `${id}-error`;
  const described = [help ? helpId : null, error ? errorId : null].filter(Boolean).join(" ");
  return (
    <div data-ui="switch" data-size={size} className={styles.root}>
      <label className={styles.row}>
        <input
          type="checkbox"
          role="switch"
          className={styles.input}
          checked={checked}
          disabled={disabled || busy}
          aria-busy={busy || undefined}
          aria-invalid={error ? true : undefined}
          aria-describedby={described || undefined}
          onChange={(e) => onChange(e.target.checked)}
        />
        <span className={styles.text}>
          <span className={styles.label}>{label}</span>
          {help && (
            <span id={helpId} className={styles.help}>
              {help}
            </span>
          )}
        </span>
        {showState && <span className={styles.state}>{checked ? "On" : "Off"}</span>}
        <span className={styles.track} aria-hidden="true" />
      </label>
      {error && (
        <span id={errorId} role="alert" className={styles.error}>
          {errorIcon && (
            <span className={styles.errorIcon} aria-hidden="true">
              {errorIcon}
            </span>
          )}
          <span>{error}</span>
        </span>
      )}
    </div>
  );
}
