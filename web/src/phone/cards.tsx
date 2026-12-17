import type { ReactNode } from "react";
import type { FeedItem } from "../shared/feed";
import { fmtBytes } from "../shared/size";
import { ago } from "../island/state";
import { Button, Icon, Progress, type IconName } from "../ui";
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
      <Icon name={KIND_ICON[kind]} size={square ? 20 : 24} />
      {ext && !square && <span className={styles.ext}>{ext}</span>}
    </span>
  );
}

export interface FeedCardProps {
  item: FeedItem;
  now: number;
  query?: string;
  state?: CardState;
  away?: boolean;
  transferState?: string;
  transferPct?: number;
  onCopy: () => void;
  onDownload: () => void;
}

function FileAction({ props }: { props: FeedCardProps }) {
  const { item, away, transferState, onDownload } = props;
  if (item.direction === "pc->phone") {
    if (transferState === "sending") return <span className={styles.sub}>Sending</span>;
    const again = transferState === "done";
    return (
      <Button size="touch" variant={again ? "glass" : "primary"} icon={<Icon name="download" size={16} />} disabled={away} onClick={onDownload}>
        {again ? "Download again" : "Download"}
      </Button>
    );
  }
  if (transferState === "receiving") return <span className={styles.sub}>Sending</span>;
  if (transferState === "failed") return <span className={styles.bad}>Failed</span>;
  return <span className={styles.ok}>Sent</span>;
}

export function FeedCard(props: FeedCardProps) {
  const { item, now, query = "", state = "idle", transferPct, onCopy } = props;
  const incoming = item.direction === "pc->phone";
  const f = item.file;
  const kind = itemKind(item);
  const link = kind === "link" ? displayLink(item.text) : null;
  return (
    <article
      data-ui="card"
      data-id={item.id}
      className={styles.card}
      data-out={!incoming || undefined}
      data-selected={state === "selected" || undefined}
    >
      <div className={styles.meta}>
        <Icon name={incoming ? "pc" : "phone"} size={16} />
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
          {!incoming && <FileAction props={props} />}
        </div>
      ) : link ? (
        <div className={styles.row}>
          <Icon name="link" />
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
          <div className={styles.acts}>
            <FileAction props={props} />
          </div>
        )
      ) : (
        <div className={styles.acts}>
          <Button
            size="touch"
            variant={state === "copied" ? "done" : "glass"}
            icon={state === "copied" ? undefined : <Icon name="copy" size={16} />}
            onClick={onCopy}
          >
            {state === "copied" ? "Copied" : "Copy"}
          </Button>
        </div>
      )}
    </article>
  );
}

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
