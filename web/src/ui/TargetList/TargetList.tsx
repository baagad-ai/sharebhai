import { useRef, useState } from "react";
import type { KeyboardEvent, ReactNode, Ref } from "react";
import { rovingNext } from "../keys";
import styles from "./TargetList.module.css";

export type TargetTone = "default" | "away" | "add";

export interface Target {
  id: string;
  title: string;
  sub?: string;
  icon: ReactNode;
  tone?: TargetTone;
}

export interface TargetOptionProps {
  target: Target;
  hot: boolean;
  interactive: boolean;
  busy?: boolean;
  tabIndex?: number;
  ref?: Ref<HTMLButtonElement>;
  onClick?: () => void;
  onPointerEnter?: () => void;
}

export function TargetOption({ target, hot, interactive, busy, tabIndex, ref, onClick, onPointerEnter }: TargetOptionProps) {
  const common = {
    "data-ui": "target",
    "data-target": target.id,
    "data-hot": hot || undefined,
    "data-tone": target.tone ?? "default",
    className: styles.option,
    onPointerEnter,
  };
  const body = (
    <>
      <span className={styles.icon} aria-hidden="true">
        {target.icon}
      </span>
      <span className={styles.copy}>
        <span className={styles.title}>{target.title}</span>
        {target.sub && <span className={styles.sub}>{target.sub}</span>}
      </span>
    </>
  );
  if (!interactive) return <div {...common}>{body}</div>;
  return (
    <button
      {...common}
      ref={ref}
      type="button"
      role="option"
      aria-selected={hot}
      aria-disabled={busy || undefined}
      tabIndex={tabIndex}
      onClick={busy ? undefined : onClick}
    >
      {body}
    </button>
  );
}

export interface TargetListProps {
  label: string;
  layout: "row" | "column";
  mode: "passive" | "choose";
  targets: Target[];
  hot?: string | null;
  busy?: boolean;
  density?: "cards" | "rows";
  onHot?: (id: string | null) => void;
  onChoose?: (id: string) => void;
  onCancel?: () => void;
}

export function TargetList({ label, layout, mode, targets, hot, busy, density = "cards", onHot, onChoose, onCancel }: TargetListProps) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const startAt = Math.max(
    0,
    targets.findIndex((t) => t.id === hot),
  );
  const [active, setActive] = useState(startAt);
  const [own, setOwn] = useState<string | null>(hot ?? null);

  if (mode === "passive") {
    const current = hot !== undefined ? hot : own;
    const set = (id: string | null) => {
      setOwn(id);
      onHot?.(id);
    };
    return (
      <ul data-ui="target-list" data-layout={layout} data-density={density} aria-label={label} className={styles.list} onPointerLeave={() => set(null)}>
        {targets.map((t) => (
          <li key={t.id} className={styles.item}>
            <TargetOption target={t} hot={t.id === current} interactive={false} onPointerEnter={() => set(t.id)} />
          </li>
        ))}
      </ul>
    );
  }

  const move = (i: number) => {
    setActive(i);
    refs.current[i]?.focus();
    onHot?.(targets[i].id);
  };
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onCancel?.();
      return;
    }
    const next = rovingNext(e.key, active, targets.length, "both");
    if (next === null) return;
    e.preventDefault();
    move(next);
  };
  return (
    <div
      role="listbox"
      aria-label={label}
      aria-orientation={layout === "row" ? "horizontal" : "vertical"}
      data-ui="target-list"
      data-layout={layout}
      data-density={density}
      className={styles.list}
      onKeyDown={onKeyDown}
    >
      {targets.map((t, i) => (
        <TargetOption
          key={t.id}
          target={t}
          hot={i === active}
          interactive
          busy={busy}
          tabIndex={i === active ? 0 : -1}
          ref={(el) => {
            refs.current[i] = el;
          }}
          onClick={() => onChoose?.(t.id)}
        />
      ))}
    </div>
  );
}
