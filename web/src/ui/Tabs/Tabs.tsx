import { useRef } from "react";
import type { KeyboardEvent } from "react";
import { rovingNext } from "../keys";
import styles from "./Tabs.module.css";

export interface TabItem {
  id: string;
  label: string;
  count?: number;
}

export interface TabsProps {
  label: string;
  tabs: TabItem[];
  value: string;
  onChange: (id: string) => void;
  panelId: string;
}

export const tabDomId = (panelId: string, tabId: string) => `${panelId}-tab-${tabId}`;

export function Tabs({ label, tabs, value, onChange, panelId }: TabsProps) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const selected = Math.max(
    0,
    tabs.findIndex((t) => t.id === value),
  );
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const next = rovingNext(e.key, selected, tabs.length, "horizontal");
    if (next === null) return;
    e.preventDefault();
    refs.current[next]?.focus();
    onChange(tabs[next].id);
  };
  return (
    <div role="tablist" aria-label={label} data-ui="tabs" className={styles.tabs} onKeyDown={onKeyDown}>
      {tabs.map((t, i) => (
        <button
          key={t.id}
          ref={(el) => {
            refs.current[i] = el;
          }}
          id={tabDomId(panelId, t.id)}
          type="button"
          role="tab"
          aria-selected={i === selected}
          aria-controls={panelId}
          tabIndex={i === selected ? 0 : -1}
          data-ui="tab"
          data-on={i === selected || undefined}
          className={styles.tab}
          onClick={() => onChange(t.id)}
        >
          {t.label}
          {t.count !== undefined && <em className={styles.count}>{t.count}</em>}
        </button>
      ))}
    </div>
  );
}
