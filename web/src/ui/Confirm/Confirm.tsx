import { useEffect, useId, useRef } from "react";
import { Button } from "../Button/Button";
import styles from "./Confirm.module.css";

export interface ConfirmProps {
  question: string;
  detail: string;
  safeLabel: string;
  riskyLabel: string;
  onSafe: () => void;
  onRisky: () => void;
  busy?: boolean;
  inline?: boolean;
}

export function Confirm({ question, detail, safeLabel, riskyLabel, onSafe, onRisky, busy = false, inline = false }: ConfirmProps) {
  const id = useId();
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    root.current?.querySelector<HTMLElement>("[data-safe]")?.focus({ focusVisible: true } as FocusOptions);
  }, []);
  return (
    <div
      ref={root}
      role="alertdialog"
      data-ui="confirm"
      data-inline={inline || undefined}
      className={styles.confirm}
      aria-labelledby={`${id}-q`}
      aria-describedby={`${id}-d`}
      onClick={(e) => e.stopPropagation()}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.preventDefault();
        e.stopPropagation();
        onSafe();
      }}
    >
      <h3 id={`${id}-q`} className={styles.question}>
        {question}
      </h3>
      <p id={`${id}-d`} className={styles.detail}>
        {detail}
      </p>
      <div className={styles.actions}>
        <Button size="compact" data-safe="true" onClick={onSafe}>
          {safeLabel}
        </Button>
        <Button size="compact" variant="danger-solid" busy={busy} onClick={onRisky}>
          {riskyLabel}
        </Button>
      </div>
    </div>
  );
}
