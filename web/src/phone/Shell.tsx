import type { ReactNode } from "react";
import { BHAI_LABEL, Bhai, Chip, type BhaiState } from "../ui";
import styles from "./shell.module.css";

export interface HeaderChip {
  tone: "ok" | "warn";
  text: string;
}

export const HTTPS_CHIP: HeaderChip = { tone: "ok", text: "HTTPS" };
export const HTTP_CHIP: HeaderChip = { tone: "warn", text: "Plain HTTP" };

export function Screen({
  face,
  label,
  chip,
  dim = false,
  onTap,
  dock,
  children,
}: {
  face: BhaiState;
  label: string;
  chip?: HeaderChip;
  dim?: boolean;
  onTap?: () => void;
  dock?: ReactNode;
  children: ReactNode;
}) {
  const inner = (
    <>
      <Bhai state={face} size={40} label={BHAI_LABEL[face]} />
      <span className={styles.t} data-dim={dim || undefined}>
        {label}
      </span>
      {chip && (
        <span className={styles.chip}>
          <Chip tone={chip.tone} dot>
            {chip.text}
          </Chip>
        </span>
      )}
    </>
  );
  return (
    <div className={styles.root}>
      <div className={styles.col} data-ui="phone-screen">
        {onTap ? (
          <button
            type="button"
            data-ui="phone-header"
            className={styles.cap}
            onClick={onTap}
            aria-label={`${label}${chip ? `. ${chip.text}` : ""}. Connection details`}
          >
            {inner}
          </button>
        ) : (
          <header data-ui="phone-header" className={styles.cap}>
            {inner}
          </header>
        )}
        {children}
        {dock && (
          <div className={styles.dock} data-ui="dock">
            {dock}
          </div>
        )}
      </div>
    </div>
  );
}

export function Body({ children, tight = false }: { children: ReactNode; tight?: boolean }) {
  return (
    <main className={styles.body} data-tight={tight || undefined}>
      {children}
    </main>
  );
}

export function Center({ children, top }: { children: ReactNode; top?: "asking" | "waiting" | "empty" | "done" | "stop" }) {
  return (
    <div className={styles.center} data-top={top}>
      {children}
    </div>
  );
}

export function Heading({ children }: { children: ReactNode }) {
  return <h1 className={styles.h1}>{children}</h1>;
}

export function Lead({ children }: { children: ReactNode }) {
  return <p className={styles.lead}>{children}</p>;
}

export function Stack({ children }: { children: ReactNode }) {
  return <div className={styles.stack}>{children}</div>;
}

export function Foot({ children, center = false }: { children: ReactNode; center?: boolean }) {
  return (
    <div className={styles.foot} data-center={center || undefined}>
      {children}
    </div>
  );
}
