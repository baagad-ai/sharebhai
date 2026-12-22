import { memo, type ReactNode } from "react";
import type { FeedItem } from "../shared/feed";
import { fmtBytes, percent, type Transfer } from "../shared/size";
import { ago } from "../shared/time";
import { useMovingOf, type ProgressSource } from "../pc/progressStore";
import { Button, Progress, type IconName } from "../ui";
import { Glyph } from "./glyph";
import { displayLink, extLabel, highlight, itemKind, type ItemKind } from "./logic";
import { uploadPercent, type Upload } from "./uploads";
import styles from "./home.module.css";

export type CardState = "idle" | "selected" | "copied";

function Marked({ text, query }: { text: string; query: string }) {
  return (
    <>
      {highlight(text, query).map((p, i) =>
        p.hit ? (
          <mark key={i} className={styles.hl}>
            {p.text}
          </mark>
        ) : (
          p.text
        ),
      )}
    </>
  );
}

const KIND_ICON: Record<ItemKind, IconName> = { text: "text", link: "link", photo: "image", video: "video", file: "file" };

export function Thumb({ name, kind, square = false }: { name: string; kind: ItemKind; square?: boolean }) {
  const ext = extLabel(name);
  return (
    <span className={styles.thumb} data-square={square || undefined} data-ext={ext && !square ? ext : undefined} aria-hidden="true">
      <Glyph name={KIND_ICON[kind]} size={square ? 20 : 24} />
    </span>
  );
}

function transferOf(item: FeedItem, transfers: Record<number, Transfer>): { state: string; pct?: number } {
  const t = transfers[item.id];
  const state = t?.state ?? item.file?.state ?? "";
  return { state, pct: t && (state === "sending" || state === "receiving") ? percent(t.done, t.size) : undefined };
}

export interface FeedCardProps {
  item: FeedItem;
  now: number;
  query?: string;
  state?: CardState;
  away?: boolean;
  progress: ProgressSource;
  onCopy: (item: FeedItem) => void;
  onDownload: (id: number) => void;
}

function FileAction({ item, away, transferState, onDownload }: { item: FeedItem; away?: boolean; transferState?: string; onDownload: (id: number) => void }) {
  if (item.direction === "pc->phone") {
    if (transferState === "sending") return <span className={styles.sub}>Sending</span>;
    const again = transferState === "done";
    return (
      <Button size="touch" variant={again ? "glass" : "primary"} icon={<Glyph name="download" size={16} />} disabled={away} onClick={() => onDownload(item.id)}>
        {again ? "Download again" : "Download"}
      </Button>
    );
  }
  if (transferState === "receiving") return <span className={styles.sub}>Sending</span>;
  if (transferState === "failed") return <span className={styles.bad}>Failed</span>;
  return <span className={styles.ok}>Sent</span>;
}

function FeedCardBase({ item, now, query = "", state = "idle", away, progress, onCopy, onDownload }: FeedCardProps) {
  const live = useMovingOf(progress, item.id);
  const t = item.file ? transferOf(item, live) : null;
  const transferState = t?.state;
  const transferPct = t?.pct;
  const action = <FileAction item={item} away={away} transferState={transferState} onDownload={onDownload} />;
  const incoming = item.direction === "pc->phone";
  const f = item.file;
  const kind = itemKind(item);
  const link = kind === "link" ? displayLink(item.text) : null;
  return (
    <article
      data-ui="card"
      data-id={item.id}
      tabIndex={-1}
      className={styles.card}
      data-out={!incoming || undefined}
      data-selected={state === "selected" || undefined}
    >
      <div className={styles.meta}>
        <Glyph name={incoming ? "pc" : "phone"} size={16} />
        {incoming ? "From PC" : "From this phone"} · {ago(item.createdAt, now)}
      </div>
      {f ? (
        <div className={styles.row}>
          <Thumb name={f.name} kind={kind} />
          <div className={styles.grow}>
            <span className={styles.fn}>
              <Marked text={f.name} query={query} />
            </span>
            <span className={styles.sub}>{fmtBytes(f.size)}</span>
          </div>
          {!incoming && action}
        </div>
      ) : link ? (
        <div className={styles.row}>
          <Glyph name="link" />
          <div className={styles.grow}>
            <span className={styles.fn} data-text>
              <Marked text={link.host} query={query} />
            </span>
            <span className={styles.sub}>
              <Marked text={link.path} query={query} />
            </span>
          </div>
        </div>
      ) : (
        <p className={styles.text} data-text>
          <Marked text={item.text} query={query} />
        </p>
      )}
      {transferPct !== undefined && f && <Progress value={transferPct} label={`${f.name} progress`} />}
      {f ? (
        incoming && (
          <div className={styles.acts}>{action}</div>
        )
      ) : (
        <Button
          size="touch"
          variant={state === "copied" ? "done" : "glass"}
          icon={state === "copied" ? undefined : <Glyph name="copy" size={16} />}
          onClick={() => onCopy(item)}
        >
          {state === "copied" ? "Copied" : "Copy"}
        </Button>
      )}
    </article>
  );
}

export const FeedCard = memo(FeedCardBase);

function UploadStatus({ u }: { u: Upload }) {
  if (u.status === "error") {
    return (
      <span className={styles.bad} role="alert">
        {u.error}
      </span>
    );
  }
  if (u.status === "done") {
    return (
      <span className={styles.ok} role="status">
        {fmtBytes(u.size)} · Sent
      </span>
    );
  }
  if (u.status === "queued") {
    return (
      <span className={styles.mono} role="status">
        {fmtBytes(u.size)} · Waiting
      </span>
    );
  }
  return (
    <span className={styles.mono} role="status">
      {fmtBytes(u.size)} · <span aria-live="off">{uploadPercent(u)}%</span>
    </span>
  );
}

export function UploadCard({
  u,
  onCancel,
  onResend,
  onDismiss,
}: {
  u: Upload;
  onCancel: () => void;
  onResend: () => void;
  onDismiss: () => void;
}) {
  const kind = itemKind({ text: u.name, file: { name: u.name, size: u.size, mime: u.file.type, state: "", thumb: false } });
  let action: ReactNode = null;
  if (u.status === "sending" || u.status === "queued") {
    action = (
      <Button size="touch" variant="quiet" onClick={onCancel}>
        Cancel
      </Button>
    );
  } else if (u.status === "error") {
    action = u.retryable ? (
      <Button size="touch" variant="glass" onClick={onResend}>
        Pick again
      </Button>
    ) : (
      <Button size="touch" variant="quiet" onClick={onDismiss}>
        Remove
      </Button>
    );
  }
  return (
    <article data-ui="upload" className={styles.card} data-failed={u.status === "error" || undefined}>
      <div className={styles.row}>
        <Thumb name={u.name} kind={kind} square />
        <div className={styles.grow}>
          <span className={styles.fn}>{u.name}</span>
          <UploadStatus u={u} />
        </div>
        {action}
      </div>
      {u.status === "sending" && <Progress value={uploadPercent(u)} label={`${u.name} upload progress`} />}
    </article>
  );
}
