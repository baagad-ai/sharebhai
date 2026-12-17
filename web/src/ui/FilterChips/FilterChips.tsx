import { useRef } from "react";
import type { KeyboardEvent } from "react";
import { rovingNext } from "../keys";
import styles from "./FilterChips.module.css";

export interface FilterOption {
  id: string;
  label: string;
  count?: number;
}

export interface FilterChipsProps {
  label: string;
  options: FilterOption[];
  value: string;
  onChange: (id: string) => void;
  size?: "compact" | "touch";
}

export function FilterChips({ label, options, value, onChange, size = "compact" }: FilterChipsProps) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const selected = Math.max(
    0,
    options.findIndex((o) => o.id === value),
  );
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const next = rovingNext(e.key, selected, options.length, "horizontal");
    if (next === null) return;
    e.preventDefault();
    refs.current[next]?.focus();
    onChange(options[next].id);
  };
  return (
    <div role="radiogroup" aria-label={label} data-ui="filter-chips" data-size={size} className={styles.row} onKeyDown={onKeyDown}>
      {options.map((o, i) => (
        <button
          key={o.id}
          ref={(el) => {
            refs.current[i] = el;
          }}
          type="button"
          role="radio"
          aria-checked={i === selected}
          tabIndex={i === selected ? 0 : -1}
          data-ui="filter-chip"
          data-on={i === selected || undefined}
          className={styles.chip}
          onClick={() => onChange(o.id)}
        >
          {o.label}
          {o.count !== undefined && o.count > 0 && <em className={styles.count}>{o.count}</em>}
        </button>
      ))}
    </div>
  );
}
