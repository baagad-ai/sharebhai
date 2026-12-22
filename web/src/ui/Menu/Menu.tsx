import { useEffect, useId, useLayoutEffect, useRef } from "react";
import type { KeyboardEvent, ReactNode, RefObject } from "react";
import { rovingNext } from "../keys";
import styles from "./Menu.module.css";

export interface MenuItem {
  id: string;
  label: string;
  icon?: ReactNode;
  shortcut?: string;
  hint?: string;
  note?: string;
  noteOf?: string;
  trailing?: ReactNode;
  disabled?: boolean;
  danger?: boolean;
  keepOpen?: boolean;
  separatorBefore?: boolean;
  onSelect: () => void;
}

export interface MenuProps {
  label: string;
  items: MenuItem[];
  onClose: () => void;
  opener?: RefObject<HTMLElement | null>;
  heading?: string;
  onBack?: () => void;
  backIcon?: ReactNode;
}

export const closesAfterChoose = (row: Pick<MenuItem, "id" | "keepOpen">): boolean => row.id !== "back" && !row.keepOpen;

export function Menu({ label, items, onClose, opener, heading, onBack, backIcon }: MenuProps) {
  const uid = useId();
  const root = useRef<HTMLDivElement>(null);
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const rows: MenuItem[] = onBack
    ? [...items, { id: "back", label: "Back", icon: backIcon, separatorBefore: true, onSelect: onBack }]
    : items;

  const latestClose = useRef(onClose);
  latestClose.current = onClose;

  useLayoutEffect(() => {
    refs.current[0]?.focus();
  }, []);

  useEffect(() => {
    const away = (e: PointerEvent) => {
      const target = e.target as Node;
      if (root.current?.contains(target) || opener?.current?.contains(target)) return;
      latestClose.current();
    };
    document.addEventListener("pointerdown", away);
    return () => document.removeEventListener("pointerdown", away);
  }, [opener]);

  const closeToOpener = () => {
    onClose();
    opener?.current?.focus();
  };

  const choose = (row: MenuItem) => {
    if (row.disabled) return;
    row.onSelect();
    if (closesAfterChoose(row)) closeToOpener();
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeToOpener();
      return;
    }
    if (e.key === "Tab") {
      opener?.current?.focus();
      onClose();
      return;
    }
    if (e.key === "ArrowLeft" && onBack) {
      e.preventDefault();
      onBack();
      return;
    }
    const current = refs.current.findIndex((el) => el === document.activeElement);
    const next = rovingNext(e.key, current, rows.length, "vertical");
    if (next === null) return;
    e.preventDefault();
    refs.current[next]?.focus();
  };

  return (
    <div ref={root} role="menu" aria-label={heading ?? label} data-ui="menu" className={styles.menu} onKeyDown={onKeyDown}>
      {heading && (
        <div className={styles.head} aria-hidden="true">
          {heading}
        </div>
      )}
      {rows.map((row, i) => (
        <MenuRow
          key={row.id}
          row={row}
          index={i}
          refs={refs}
          uid={uid}
          onChoose={() => choose(row)}
        />
      ))}
    </div>
  );
}

function MenuRow({
  row,
  index,
  refs,
  uid,
  onChoose,
}: {
  row: MenuItem;
  index: number;
  refs: RefObject<(HTMLButtonElement | null)[]>;
  uid: string;
  onChoose: () => void;
}) {
  const noteId = `${uid}-note-${row.noteOf ?? row.id}`;
  return (
    <>
      {row.separatorBefore && <div role="separator" className={styles.sep} />}
      <button
        ref={(el) => {
          refs.current[index] = el;
        }}
        type="button"
        role="menuitem"
        tabIndex={-1}
        aria-disabled={row.disabled || undefined}
        aria-describedby={row.note || row.noteOf ? noteId : undefined}
        data-danger={row.danger || undefined}
        className={styles.item}
        onClick={onChoose}
      >
        {row.icon && (
          <span className={styles.icon} aria-hidden="true">
            {row.icon}
          </span>
        )}
        <span className={styles.label}>{row.label}</span>
        {row.shortcut && <kbd className={styles.kbd}>{row.shortcut}</kbd>}
        {row.trailing && (
          <span className={styles.trailing} aria-hidden="true">
            {row.trailing}
          </span>
        )}
        {row.hint && <span className={styles.hint}>{row.hint}</span>}
      </button>
      {row.note && (
        <div role="none" id={noteId} className={styles.note}>
          {row.note}
        </div>
      )}
    </>
  );
}
