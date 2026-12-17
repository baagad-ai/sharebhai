import { useEffect, useRef, useState, type ReactNode } from "react";
import { approve, deny, type PostResult } from "../pc/api";
import { copyText } from "../pc/clipboard";
import type { BhaiEnergy, PendingRequest } from "../pc/types";
import type { FeedItem } from "../shared/feed";
import { fmtBytes, type Transfer } from "../shared/size";
import { Bhai, BHAI_LABEL, Button, Icon, Progress, applyEnergy, type BhaiState, type IconName } from "../ui";
import { cancelFile, openUrl, revealFile, thumbUrl } from "./api";
import styles from "./Peeks.module.css";
import { COPIED_MS, middleEllipsis, noticePeek, peekSub, peekTitle, savedTo, sizeProgress } from "./peekText";
import { linkParts, isLink, type Peek } from "./state";
import { useReducedMotion } from "./useReducedMotion";

export interface PeekProps {
  peek: Peek | null;
  item?: FeedItem;
  request?: PendingRequest;
  toClipboard: boolean;
  receiveDir?: string;
  sending?: Transfer;
  showBhai?: boolean;
  energy?: BhaiEnergy;
  onHold?: (held: boolean) => void;
  now?: number;
  onView?: (id: number) => void;
  thumbFor?: (id: number) => string | undefined;
}

interface Look {
  showBhai: boolean;
  energy: BhaiEnergy;
  onHold?: (held: boolean) => void;
}

const NAME_MAX = 34;

function Lead({ state, icon, look }: { state: BhaiState; icon: IconName; look: Look }) {
  const reduced = useReducedMotion();
  if (look.showBhai) {
    const shown = applyEnergy(state, look.energy, reduced);
    return <Bhai state={shown} size={46} label={BHAI_LABEL[shown]} />;
  }
  return (
    <span className={styles.kicon}>
      <Icon name={icon} size={20} />
    </span>
  );
}

function Frame(p: {
  look: Look;
  state: BhaiState;
  icon: IconName;
  title: string;
  full?: string;
  sub?: ReactNode;
  role?: "status" | "alertdialog";
  label?: string;
  children?: ReactNode;
  acts?: ReactNode;
}) {
  return (
    <div
      className={styles.peek}
      data-ui="peek"
      role={p.role ?? "status"}
      aria-label={p.label}
      onFocus={() => p.look.onHold?.(true)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) p.look.onHold?.(false);
      }}
    >
      <div className={styles.head}>
        <Lead state={p.state} icon={p.icon} look={p.look} />
        <div className={styles.who}>
          <b title={p.full}>{p.title}</b>
          {p.sub && <span>{p.sub}</span>}
        </div>
      </div>
      {p.children}
      {p.acts && <div className={styles.acts}>{p.acts}</div>}
    </div>
  );
}

function ErrorLine({ children }: { children: ReactNode }) {
  return (
    <div className={styles.error} role="alert">
      <Icon name="alert" size={16} />
      {children}
    </div>
  );
}

function PairPeek({ request, look }: { request: PendingRequest; look: Look }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const denyRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (document.hasFocus()) denyRef.current?.focus();
  }, []);
  const decide = async (action: (id: string) => Promise<PostResult>) => {
    setBusy(true);
    const r = await action(request.id);
    if (!r.ok) {
      setBusy(false);
      setError(r.error);
    }
  };
  return (
    <Frame
      look={look}
      state="surprised"
      icon="phone"
      role="alertdialog"
      label="A device wants to connect"
      title={`${request.deviceName} wants to connect`}
      sub={
        <>
          Code <span className={styles.code}>{request.code}</span>. Check it matches the phone.
        </>
      }
      acts={
        <>
          <Button ref={denyRef} disabled={busy} onClick={() => decide(deny)}>
            Deny
          </Button>
          <Button variant="primary" icon={<Icon name="check" size={16} />} disabled={busy} onClick={() => decide(approve)}>
            Allow
          </Button>
        </>
      }
    >
      {error && <ErrorLine>{error}</ErrorLine>}
    </Frame>
  );
}

function selectAll(el: HTMLElement | null) {
  const sel = window.getSelection();
  if (!el || !sel) return;
  const range = document.createRange();
  range.selectNodeContents(el);
  sel.removeAllRanges();
  sel.addRange(range);
}

function ItemPeek({ item, toClipboard, now, look }: { item: FeedItem; toClipboard: boolean; now: number; look: Look }) {
  const [copy, setCopy] = useState<"idle" | "done" | "failed">("idle");
  const [error, setError] = useState("");
  const body = useRef<HTMLDivElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const link = isLink(item.text);
  const parts = linkParts(item.text);
  const onCopy = async () => {
    clearTimeout(timer.current);
    const ok = await copyText(item.text);
    setCopy(ok ? "done" : "failed");
    if (ok) timer.current = setTimeout(() => setCopy("idle"), COPIED_MS);
    else selectAll(body.current);
  };
  const state: BhaiState = copy === "done" ? "happy" : copy === "failed" ? "worried" : "glance";
  const copyButton =
    copy === "done" ? (
      <Button variant="done">Copied</Button>
    ) : (
      <Button variant={link || copy === "failed" ? "glass" : "primary"} icon={<Icon name="copy" size={16} />} onClick={onCopy}>
        Copy
      </Button>
    );
  return (
    <Frame
      look={look}
      state={state}
      icon={link ? "link" : "text"}
      title={peekTitle(item)}
      sub={peekSub(item, { toClipboard, copyFailed: copy === "failed", now })}
      acts={
        <>
          {copyButton}
          {link && (
            <Button
              variant="primary"
              icon={<Icon name="open" size={16} />}
              onClick={async () => {
                const r = await openUrl(item.text.trim());
                setError(r.ok ? "" : r.error);
              }}
            >
              Open
            </Button>
          )}
        </>
      }
    >
      <div ref={body} className={styles.body} data-selected={copy === "failed" || undefined}>
        {link ? (
          <>
            <b className={styles.host}>{parts.host}</b>
            {parts.rest && <span className={styles.rest}>{parts.rest}</span>}
          </>
        ) : (
          <span className={styles.clamp}>{item.text}</span>
        )}
      </div>
      {copy === "failed" && <ErrorLine>Could not copy. Select the text and press Ctrl+C.</ErrorLine>}
      {error && <ErrorLine>{error}</ErrorLine>}
    </Frame>
  );
}

function FilePeek({ item, receiveDir, look, onView, thumbFor }: { item: FeedItem; receiveDir?: string; look: Look; onView?: (id: number) => void; thumbFor?: PeekProps["thumbFor"] }) {
  const f = item.file!;
  const [error, setError] = useState("");
  const folder = receiveDir ? savedTo(receiveDir) : "";
  const where = folder ? ` · saved to ${folder}` : "";
  return (
    <Frame
      look={look}
      state="happy"
      icon="file"
      title={middleEllipsis(f.name, NAME_MAX)}
      full={f.name}
      sub={`From ${item.fromDevice ?? "a phone"} · ${fmtBytes(f.size)}${where}`}
      acts={
        <>
          <Button
            icon={<Icon name="folder" size={16} />}
            onClick={async () => {
              const r = await revealFile(item.id);
              setError(r.ok ? "" : r.error);
            }}
          >
            Show in folder
          </Button>
          <Button variant="primary" icon={<Icon name="eye" size={16} />} onClick={() => onView?.(item.id)}>
            View
          </Button>
        </>
      }
    >
      {f.thumb && <img className={styles.thumb} src={thumbFor?.(item.id) ?? thumbUrl(item.id)} alt="" width={120} height={80} />}
      {error && <ErrorLine>{error}</ErrorLine>}
    </Frame>
  );
}

function NoticePeek({ text, sending, look }: { text: string; sending?: Transfer; look: Look }) {
  const n = noticePeek(text);
  const [error, setError] = useState("");
  const moving = n.state === "busy" && sending;
  return (
    <Frame
      look={look}
      state={n.state}
      icon={n.state === "worried" ? "alert" : "send"}
      title={n.title}
      sub={moving ? sizeProgress(sending.done, sending.size) : n.sub}
      acts={
        moving ? (
          <Button
            variant="quiet"
            onClick={async () => {
              const r = await cancelFile(sending.id);
              setError(r.ok ? "" : r.error);
            }}
          >
            Cancel
          </Button>
        ) : undefined
      }
    >
      {moving && (
        <div className={styles.progress}>
          <Progress value={sending.size > 0 ? (sending.done / sending.size) * 100 : 0} label={`Sending ${sending.name}`} />
        </div>
      )}
      {error && <ErrorLine>{error}</ErrorLine>}
    </Frame>
  );
}

export function Peeks({ peek, item, request, toClipboard, receiveDir, sending, showBhai = true, energy = "calm", now, onView, thumbFor, onHold }: PeekProps) {
  const look = { showBhai, energy, onHold };
  const at = now ?? Date.now();
  if (peek?.kind === "pair" && request) return <PairPeek request={request} look={look} />;
  if (peek?.kind === "notice") return <NoticePeek text={peek.text} sending={sending} look={look} />;
  if (peek?.kind === "item" && item?.file) return <FilePeek item={item} receiveDir={receiveDir} look={look} onView={onView} thumbFor={thumbFor} />;
  if (peek?.kind === "item" && item) return <ItemPeek key={item.id} item={item} toClipboard={toClipboard} now={at} look={look} />;
  return null;
}
