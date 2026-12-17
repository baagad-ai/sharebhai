import type { ComponentPropsWithRef, ReactNode } from "react";
import styles from "./Button.module.css";

export type ButtonVariant = "primary" | "glass" | "quiet" | "danger" | "danger-solid" | "done";
export type ButtonSize = "compact" | "control" | "large" | "touch";

export interface ButtonProps extends Omit<ComponentPropsWithRef<"button">, "type"> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  icon?: ReactNode;
  wide?: boolean;
  busy?: boolean;
  type?: "button" | "submit";
}

function DoneCheck() {
  return (
    <svg className={styles.check} viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M4.5 10.5l3.5 3.5 7.5-8" />
    </svg>
  );
}

export function Button({
  variant = "glass",
  size = "control",
  icon,
  wide = false,
  busy = false,
  type = "button",
  disabled,
  children,
  onClick,
  ...rest
}: ButtonProps) {
  const mark = icon ?? (variant === "done" ? <DoneCheck /> : null);
  return (
    <button
      {...rest}
      type={type}
      data-ui="button"
      data-variant={variant}
      data-size={size}
      data-wide={wide || undefined}
      className={styles.button}
      disabled={disabled}
      aria-disabled={busy || undefined}
      aria-busy={busy || undefined}
      onClick={busy ? (e) => e.preventDefault() : onClick}
    >
      {mark}
      {children}
    </button>
  );
}
