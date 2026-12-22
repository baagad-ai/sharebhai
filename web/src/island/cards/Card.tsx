import { Fragment, memo, useContext, useEffect, useRef, useState } from "react";
import { cancelFile, deleteItems, retryItem, thumbUrl } from "../api";
import { copyText } from "../../pc/clipboard";
import type { FeedItem } from "../../shared/feed";
import { copyStatus, type CopyState } from "../cards";
import { cardView, type CardActionName } from "../stripViews";
import { BhaiFace } from "../BhaiFace";
import { FilesContext, useProgressOf } from "../common";
import type { SelectMode } from "../selection";
import { Button, Icon, IconButton, Progress } from "../../ui";
import styles from "./Card.module.css";
import { CardSheet, type Sheet } from "./CardSheet";
import { stateOf, transitionLine } from "./cardText";

function CardBase({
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
  onSelect?: (id: number, mode: SelectMode) => void;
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
  const live = useProgressOf(item.id);
  const file = item.file;
  const state = stateOf(item, live);
  const model = cardView(item, { now, live, devices: ctx.devices });
  const actions = model.actions;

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

  const renderAction = (a: CardActionName) => {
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
      case "sendTo":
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
      data-kind={model.kind.toLowerCase()}
      data-selected={selected || undefined}
      data-selecting={selecting || undefined}
      data-pickable={onSelect ? true : undefined}
      className={styles.card}
      tabIndex={0}
      aria-label={model.aria}
      onClick={(e) => onSelect?.(item.id, e.shiftKey ? "range" : e.ctrlKey || e.metaKey ? "toggle" : "replace")}
      onKeyDown={(e) => {
        if (e.target !== e.currentTarget) return;
        if (e.key === "Enter") {
          if (file) {
            if (state === "done") ctx.look(item.id);
          } else void copyText(item.text);
        }
        if (e.key === " " && onSelect) {
          e.preventDefault();
          onSelect(item.id, "toggle");
        }
      }}
    >
      {onSelect && (
        <button
          type="button"
          data-ui="card-pick"
          className={styles.pick}
          aria-pressed={!!selected}
          aria-label={model.pickLabel}
          onClick={(e) => {
            e.stopPropagation();
            onSelect(item.id, e.shiftKey ? "range" : "toggle");
          }}
        >
          <span>
            <Icon name="check" size={16} />
          </span>
        </button>
      )}
      <div className={styles.kind} data-ui="card-kind">
        <Icon name={model.icon} size={16} />
        {model.kind}
        {model.pinned && (
          <span className={styles.pinned} role="img" aria-label="Pinned">
            <Icon name="pin" size={16} />
          </span>
        )}
      </div>
      <div className={styles.body}>
        {model.failed ? (
          <div className={styles.failed}>
            <BhaiFace state="worried" size={28} energy={ctx.energy} show={ctx.showBhai} />
            <p className={styles.failedText}>{model.failedLine}</p>
          </div>
        ) : model.progress !== undefined ? (
          <>
            <span className={styles.name}>{model.fileName}</span>
            <Progress value={model.progress} label={`${model.fileName} ${model.progress}%`} />
          </>
        ) : model.thumb !== undefined ? (
          <>
            <img className={styles.thumb} src={ctx.thumbFor?.(item.id) ?? thumbUrl(item.id)} alt={model.fileName} loading="lazy" decoding="async" draggable={false} />
            {model.nameInRow && <span className={styles.fname}>{model.fileName}</span>}
          </>
        ) : model.fileName !== undefined ? (
          <div className={styles.fileRow}>
            <div className={styles.tile}>
              <Icon name="file" size={24} />
              {model.ext && <span className={styles.ext}>{model.ext}</span>}
            </div>
            {model.nameInRow && <span className={styles.fname}>{model.fileName}</span>}
          </div>
        ) : model.link ? (
          <div className={styles.link}>
            <span className={styles.host}>{model.link.host}</span>
            {model.link.rest && <span className={styles.path}>{model.link.rest}</span>}
          </div>
        ) : (
          <p className={styles.text}>{model.title}</p>
        )}
      </div>
      <div className={styles.meta} data-ui="card-meta">
        {model.meta}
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

export const Card = memo(CardBase);
