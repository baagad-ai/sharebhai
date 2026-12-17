import { Fragment, useContext, useEffect, useRef, useState } from "react";
import { cancelFile, deleteItems, retryItem, thumbUrl } from "../api";
import { copyText } from "../../pc/clipboard";
import type { FeedItem } from "../../shared/feed";
import { kindOf, linkParts, progressOf } from "../state";
import { cardActionsFor, copyStatus, type CardAction, type CopyState } from "../cards";
import { BhaiFace } from "../BhaiFace";
import { FilesContext, extOf } from "../common";
import type { SelectMode } from "../selection";
import { Button, Icon, IconButton, Progress } from "../../ui";
import styles from "./Card.module.css";
import { CardSheet, type Sheet } from "./CardSheet";
import { cardMeta, failedLine, kindIcon, kindLabel, nameInRow, pickLabel, senderOf, stateOf, transitionLine } from "./cardText";

export function Card({
  item,
  now,
  boards,
  selected,
  selecting,
  onSelect,
}: {
  item: FeedItem;
  now: number;
  boards: string[];
  selected?: boolean;
  selecting?: boolean;
  onSelect?: (mode: SelectMode) => void;
}) {
  const [sheet, setSheet] = useState<Sheet>(null);
  const [copy, setCopy] = useState<CopyState>("idle");
  const [retry, setRetry] = useState<{ busy: boolean; error: string }>({ busy: false, error: "" });
  const [problem, setProblem] = useState("");
  const [said, setSaid] = useState("");
  const lastState = useRef<string | undefined>(undefined);
  const copyTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const more = useRef<HTMLButtonElement>(null);
  const acts = useRef<HTMLDivElement>(null);
  useEffect(() => () => clearTimeout(copyTimer.current), []);
  const ctx = useContext(FilesContext);
  const file = item.file;
  const state = stateOf(item, ctx.progress);
  const moving = state === "receiving" || state === "sending";
  const failed = state === "failed";
  const prog = progressOf(item, ctx.progress);
  const link = !file && kindOf(item) === "link" ? linkParts(item.text) : null;
  const ext = file ? extOf(file.name) : "";
  const meta = cardMeta(item, { now, live: ctx.progress, devices: ctx.devices });
  const actions = cardActionsFor(item, ctx.progress);

  useEffect(() => {
    const line = transitionLine(lastState.current, state, item);
    lastState.current = state;
    if (line) setSaid(line);
  }, [state, item]);

  const retrySend = async () => {
    setRetry({ busy: true, error: "" });
    const r = await retryItem(item.id);
    setRetry({ busy: false, error: r.ok ? "" : r.error });
  };

  const renderAction = (a: CardAction) => {
    switch (a) {
      case "copy":
        return (
          <Button
            variant="glass"
            size="compact"
            icon={<Icon name="copy" size={16} />}
            onClick={async () => {
              const ok = await copyText(item.text);
              setCopy(ok ? "ok" : "fail");
              clearTimeout(copyTimer.current);
              copyTimer.current = setTimeout(() => setCopy("idle"), ok ? 1400 : 4000);
            }}
          >
            {copy === "ok" ? "Copied" : "Copy"}
          </Button>
        );
      case "view":
        return (
          <Button variant="glass" size="compact" icon={<Icon name="eye" size={16} />} onClick={() => ctx.look(item.id)}>
            View
          </Button>
        );
      case "cancel":
        return (
          <Button variant="quiet" size="compact" onClick={() => void cancelFile(item.id)}>
            Cancel
          </Button>
        );
      case "send-to":
        return (
          <Button variant="glass" size="compact" icon={<Icon name="send" size={16} />} onClick={() => setSheet("send")}>
            Send to…
          </Button>
        );
      case "remove":
        return (
          <Button variant="quiet" size="compact" title="Takes it off the shelf. The file stays where it is." onClick={() => void deleteItems([item.id])}>
            Remove
          </Button>
        );
      case "retry":
        return (
          <Button variant="glass" size="compact" icon={<Icon name="refresh" size={16} />} busy={retry.busy} onClick={() => void retrySend()}>
            Retry
          </Button>
        );
      case "more":
        return (
          <IconButton
            ref={more}
            label="More"
            size="compact"
            kind="quiet"
            aria-haspopup="menu"
            aria-expanded={sheet !== null}
            onClick={() => setSheet(sheet ? null : "menu")}
          >
            <Icon name="more" size={16} />
          </IconButton>
        );
    }
  };

  return (
    <article
      data-ui="card"
      data-kind={kindLabel(item).toLowerCase()}
      data-selected={selected || undefined}
      data-selecting={selecting || undefined}
      data-pickable={onSelect ? true : undefined}
      className={styles.card}
      tabIndex={0}
      aria-label={`${senderOf(item)}: ${item.text.slice(0, 80)}`}
      onClick={(e) => onSelect?.(e.shiftKey ? "range" : e.ctrlKey || e.metaKey ? "toggle" : "replace")}
      onKeyDown={(e) => {
        if (e.target !== e.currentTarget) return;
        if (e.key === "Enter") {
          if (file) {
            if (state === "done") ctx.look(item.id);
          } else void copyText(item.text);
        }
        if (e.key === " " && onSelect) {
          e.preventDefault();
          onSelect("toggle");
        }
      }}
    >
      {onSelect && (
        <button
          type="button"
          data-ui="card-pick"
          className={styles.pick}
          aria-pressed={!!selected}
          aria-label={pickLabel(item)}
          onClick={(e) => {
            e.stopPropagation();
            onSelect(e.shiftKey ? "range" : "toggle");
          }}
        >
          <span>
            <Icon name="check" size={16} />
          </span>
        </button>
      )}
      <div className={styles.kind} data-ui="card-kind">
        <Icon name={kindIcon(item)} size={16} />
        {kindLabel(item)}
        {item.pinned && (
          <span className={styles.pinned} role="img" aria-label="Pinned">
            <Icon name="pin" size={16} />
          </span>
        )}
      </div>
      <div className={styles.body}>
        {failed ? (
          <div className={styles.failed}>
            <BhaiFace state="worried" size={28} energy={ctx.energy} show={ctx.showBhai} />
            <p className={styles.failedText}>{failedLine(item)}</p>
          </div>
        ) : moving && file ? (
          <>
            <span className={styles.name}>{file.name}</span>
            <Progress value={prog.pct} label={`${file.name} ${prog.pct}%`} />
          </>
        ) : file?.thumb ? (
          <>
            <img className={styles.thumb} src={ctx.thumbFor?.(item.id) ?? thumbUrl(item.id)} alt={file.name} loading="lazy" draggable={false} />
            {nameInRow(item) && <span className={styles.fname}>{file.name}</span>}
          </>
        ) : file ? (
          <div className={styles.fileRow}>
            <div className={styles.tile}>
              <Icon name="file" size={24} />
              {ext && <span className={styles.ext}>{ext}</span>}
            </div>
            {nameInRow(item) && <span className={styles.fname}>{file.name}</span>}
          </div>
        ) : link ? (
          <div className={styles.link}>
            <span className={styles.host}>{link.host}</span>
            {link.rest && <span className={styles.path}>{link.rest}</span>}
          </div>
        ) : (
          <p className={styles.text}>{item.text}</p>
        )}
      </div>
      <div className={styles.meta} data-ui="card-meta">
        {meta}
      </div>
      <div ref={acts} className={styles.acts} data-ui="card-actions" onClick={(e) => e.stopPropagation()}>
        {actions.map((a) => (
          <Fragment key={a}>{renderAction(a)}</Fragment>
        ))}
      </div>
      <p className={styles.status} role="status">
        {copyStatus(copy) || retry.error || problem}
      </p>
      <span className="sr-only" aria-live="polite" aria-atomic="true" data-ui="card-said">
        {said}
      </span>
      {sheet && <CardSheet item={item} boards={boards} sheet={sheet} setSheet={setSheet} anchor={actions.includes("more") ? more : acts} opener={more} onProblem={setProblem} />}
    </article>
  );
}
