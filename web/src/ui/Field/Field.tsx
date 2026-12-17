import { useId } from "react";
import type { ComponentPropsWithRef, ReactNode } from "react";
import styles from "./Field.module.css";

export interface FieldProps extends Omit<ComponentPropsWithRef<"input">, "size"> {
  label: string;
  hideLabel?: boolean;
  hint?: string;
  error?: string;
  errorIcon?: ReactNode;
  size?: "md" | "lg" | "touch";
  pill?: boolean;
  leading?: ReactNode;
  hotkey?: string;
  rows?: number;
}

export function Field({
  label,
  hideLabel = false,
  hint,
  error,
  errorIcon,
  size = "md",
  pill = false,
  leading,
  hotkey,
  rows,
  className,
  ...rest
}: FieldProps) {
  const id = useId();
  const noteId = `${id}-note`;
  const note = error || hint;
  const wrapped = !hideLabel || Boolean(note);
  const box = (
    <span
      data-ui="field"
      data-size={size}
      data-pill={pill || undefined}
      data-multiline={rows !== undefined || undefined}
      data-invalid={error ? true : undefined}
      className={[styles.box, wrapped ? undefined : className].filter(Boolean).join(" ")}
    >
      {leading && (
        <span className={styles.leading} aria-hidden="true">
          {leading}
        </span>
      )}
      {rows === undefined ? (
        <input
          {...rest}
          id={id}
          className={styles.input}
          aria-label={hideLabel ? label : undefined}
          aria-invalid={error ? true : undefined}
          aria-describedby={note ? noteId : undefined}
        />
      ) : (
        <textarea
          {...(rest as unknown as ComponentPropsWithRef<"textarea">)}
          rows={rows}
          id={id}
          className={styles.input}
          data-multiline
          aria-label={hideLabel ? label : undefined}
          aria-invalid={error ? true : undefined}
          aria-describedby={note ? noteId : undefined}
        />
      )}
      {hotkey && (
        <kbd className={styles.kbd} aria-hidden="true">
          {hotkey}
        </kbd>
      )}
    </span>
  );
  if (!wrapped) return box;
  return (
    <div className={[styles.wrap, className].filter(Boolean).join(" ")}>
      {!hideLabel && (
        <label className={styles.label} htmlFor={id}>
          {label}
        </label>
      )}
      {box}
      {note && (
        <span id={noteId} className={error ? styles.error : styles.hint} role={error ? "alert" : undefined}>
          {error && errorIcon && (
            <span className={styles.errorIcon} aria-hidden="true">
              {errorIcon}
            </span>
          )}
          <span>{note}</span>
        </span>
      )}
    </div>
  );
}
