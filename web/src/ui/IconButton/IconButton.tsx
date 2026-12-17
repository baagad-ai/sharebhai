import type { ComponentPropsWithRef, ReactNode } from "react";
import styles from "./IconButton.module.css";

export type IconButtonSize = "compact" | "control" | "touch";
export type IconButtonKind = "glass" | "quiet" | "primary";

export interface IconButtonProps extends Omit<ComponentPropsWithRef<"button">, "type" | "aria-label" | "children"> {
  label: string;
  children: ReactNode;
  size?: IconButtonSize;
  kind?: IconButtonKind;
}

export function IconButton({ label, children, size = "control", kind = "quiet", ...rest }: IconButtonProps) {
  return (
    <button
      {...rest}
      type="button"
      data-ui="icon-button"
      data-size={size}
      data-kind={kind}
      className={styles.icon}
      aria-label={label}
    >
      {children}
    </button>
  );
}
