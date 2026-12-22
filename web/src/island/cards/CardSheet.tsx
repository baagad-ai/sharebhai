import { useContext, useEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { boardItems, deleteItems, openFile, pinItems, revealFile, sendFile } from "../api";
import type { PostResult } from "../../pc/api";
import type { FeedItem } from "../../shared/feed";
import { deleteCopy } from "../cards";
import { FilesContext, useProgressOf } from "../common";
import { Button, Confirm, Icon, Menu, TargetList, type MenuItem, type Target } from "../../ui";
import { BoardForm } from "./BoardForm";
import { Popover } from "./Popover";
import styles from "./CardSheet.module.css";
import { cardMenuRows, sendTargets, type MenuId } from "./cardMenu";

export type Sheet = null | "menu" | "board" | "send";

export function CardSheet({
  item,
  boards,
  sheet,
  setSheet,
  anchor,
  opener,
  onProblem,
}: {
  item: FeedItem;
  boards: string[];
  sheet: "menu" | "board" | "send";
  setSheet: (s: Sheet) => void;
  anchor: RefObject<HTMLElement | null>;
  opener: RefObject<HTMLElement | null>;
  onProblem: (line: string) => void;
}) {
  const ctx = useContext(FilesContext);
  const live = useProgressOf(item.id);
  const [sure, setSure] = useState(false);
  const [name, setName] = useState(item.board ?? "");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const surface = useRef<HTMLDivElement>(null);
  const close = () => setSheet(null);
  const closeToOpener = () => {
    close();
    opener.current?.focus();
  };
  const run = async (p: Promise<PostResult>, onDone: () => void = close) => {
    if (busy) return;
    setBusy(true);
    const r = await p;
    setBusy(false);
    if (!r.ok) setError(r.error);
    else onDone();
  };
  const quiet = async (p: Promise<PostResult>) => {
    const r = await p;
    onProblem(r.ok ? "" : r.error);
  };

  useEffect(() => {
    const away = (e: PointerEvent) => {
      const t = e.target as Node;
      if (surface.current?.contains(t) || anchor.current?.contains(t)) return;
      setSheet(null);
    };
    document.addEventListener("pointerdown", away);
    return () => document.removeEventListener("pointerdown", away);
  }, [anchor, setSheet]);

  useEffect(() => {
    if (sheet === "send") surface.current?.querySelector<HTMLElement>('[role="option"][tabindex="0"]')?.focus();
  }, [sheet]);

  const file = item.file;
  const choose: Record<MenuId, () => void> = {
    reveal: () => void quiet(revealFile(item.id)),
    open: () => void quiet(openFile(item.id)),
    send: () => setSheet("send"),
    pin: () => void quiet(pinItems([item.id], !item.pinned)),
    board: () => setSheet("board"),
    unboard: () => void quiet(boardItems([item.id], "")),
    delete: () => setSure(true),
  };
  const keep = new Set<MenuId>(["send", "board", "delete"]);
  const items: MenuItem[] = cardMenuRows(item, live).map((r) => ({
    id: r.id,
    label: r.label,
    icon: <Icon name={r.icon} size={20} />,
    disabled: r.disabled,
    note: r.note,
    noteOf: r.noteOf,
    trailing: r.trailing ? <Icon name="chev" size={16} /> : undefined,
    danger: r.danger,
    separatorBefore: r.separatorBefore,
    keepOpen: keep.has(r.id),
    onSelect: choose[r.id],
  }));

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    closeToOpener();
  };

  if (sheet === "menu" && !sure) {
    return (
      <Popover anchor={anchor} key="menu">
        <div ref={surface} className={styles.menuBox}>
          <Menu label="More actions" items={items} onClose={close} opener={opener} />
        </div>
      </Popover>
    );
  }

  if (sheet === "menu") {
    return (
      <Popover anchor={anchor} key="delete">
        <div ref={surface} className={styles.surface}>
          <Confirm {...deleteCopy(item)} onSafe={() => setSure(false)} onRisky={() => void run(deleteItems([item.id]))} busy={busy} />
          {error && (
            <p className={styles.error} role="alert">
              {error}
            </p>
          )}
        </div>
      </Popover>
    );
  }

  if (sheet === "send") {
    const targets: Target[] = sendTargets(ctx.devices, true).map((t) => ({
      id: t.id,
      title: t.title,
      sub: t.sub,
      tone: t.tone,
      icon: <Icon name={t.icon} size={20} />,
    }));
    const heading = `Send ${file?.name ?? "this"} to`;
    return (
      <Popover anchor={anchor} key="send">
        <div ref={surface} className={styles.surface} onKeyDown={onKeyDown}>
          <div className={styles.head}>
            <Icon name="send" size={16} />
            {heading}
          </div>
          {targets.length > 0 ? (
            <TargetList
              label={heading}
              layout="column"
              mode="choose"
              density="rows"
              busy={busy}
              targets={targets}
              onChoose={(id) => void run(sendFile(item.id, id === "all" ? "all" : [id]))}
              onCancel={closeToOpener}
            />
          ) : (
            <p className={styles.note}>No phones yet. Add a phone, then send this to it.</p>
          )}
          {error && (
            <p className={styles.error} role="alert">
              {error}
            </p>
          )}
          <div className={styles.foot}>
            <Button variant="quiet" size="compact" icon={<Icon name="back" size={16} />} onClick={() => setSheet("menu")}>
              Back
            </Button>
          </div>
        </div>
      </Popover>
    );
  }

  return (
    <Popover anchor={anchor} key="board">
      <div ref={surface} className={styles.surface} onKeyDown={onKeyDown}>
        <div className={styles.head}>
          <Icon name="board" size={16} />
          Add to board
        </div>
        <BoardForm
          name={name}
          setName={setName}
          boards={boards}
          onSave={(n) => void run(boardItems([item.id], n))}
          onBack={() => setSheet("menu")}
        />
        {error && (
          <p className={styles.error} role="alert">
            {error}
          </p>
        )}
      </div>
    </Popover>
  );
}
