import { useLayoutEffect, useRef } from "react";
import type { KeyboardEvent, ReactNode, RefObject } from "react";
import { FOCUSABLE, trapTab } from "../keys";
import styles from "./Sheet.module.css";

export interface SheetProps {
  open: boolean;
  label: string;
  onClose: () => void;
  opener?: RefObject<HTMLElement | null>;
  children: ReactNode;
}

export function Sheet({ open, label, onClose, opener, children }: SheetProps) {
  const sheet = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (!open) return;
    const returnTo = opener?.current ?? (document.activeElement as HTMLElement | null);
    const el = sheet.current;
    if (el) (el.querySelector<HTMLElement>(FOCUSABLE) ?? el).focus();
    return () => returnTo?.focus();
  }, [open, opener]);

  if (!open) return null;

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onClose();
      return;
    }
    if (e.key !== "Tab" || !sheet.current) return;
    const stops = [...sheet.current.querySelectorAll<HTMLElement>(FOCUSABLE)];
    const next = trapTab(e.shiftKey, stops.indexOf(document.activeElement as HTMLElement), stops.length);
    if (next === null) {
      if (stops.length === 0) e.preventDefault();
      return;
    }
    e.preventDefault();
    stops[next].focus();
  };

  return (
    <div className={styles.root}>
      <div data-ui="scrim" className={styles.scrim} aria-hidden="true" onClick={onClose} />
      <div
        ref={sheet}
        role="dialog"
        aria-modal="true"
        aria-label={label}
        tabIndex={-1}
        data-ui="sheet"
        className={styles.sheet}
        onKeyDown={onKeyDown}
      >
        <div className={styles.grab} aria-hidden="true" />
        {children}
      </div>
    </div>
  );
}
