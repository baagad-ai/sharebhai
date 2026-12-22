import { useEffect, useRef, useState, type ReactNode, type Ref } from "react";
import { approve, deny, type PostResult } from "../pc/api";
import { copyText } from "../pc/clipboard";
import type { BhaiEnergy, PendingRequest } from "../pc/types";
import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import { Bhai, BHAI_LABEL, Button, Icon, Progress } from "../ui";
import { cancelFile, openUrl, revealFile, thumbUrl } from "./api";
import styles from "./Peeks.module.css";
import { COPIED_MS, PAIR_SUB_HEAD, PAIR_SUB_TAIL } from "./peekText";
import type { Peek } from "./state";
import { peekView, type ActionId, type CopyState, type PeekModel, type PeekViewInput } from "./surfaceViews";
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
  onModel?: (model: PeekModel) => void;
}

interface Look {
  showBhai: boolean;
  energy: BhaiEnergy;
  onHold?: (held: boolean) => void;
}

interface Base {
  peek: Peek;
  item?: FeedItem;
  request?: PendingRequest;
  toClipboard: boolean;
  receiveDir?: string;
  sending?: Transfer;
  now: number;
  look: Look;
  onModel?: (model: PeekModel) => void;
}

function useModel(base: Base, extra: { copy?: CopyState; error?: string; busy?: boolean }): PeekModel | null {
  const reducedMotion = useReducedMotion();
  const input: PeekViewInput = {
    peek: base.peek,
    item: base.item,
    request: base.request,
    toClipboard: base.toClipboard,
    receiveDir: base.receiveDir,
    sending: base.sending,
    copy: extra.copy ?? "idle",
    error: extra.error,
    busy: extra.busy ?? false,
    held: false,
    showBhai: base.look.showBhai,
    energy: base.look.energy,
    reducedMotion,
    now: base.now,
  };
  const model = peekView(input);
  const key = base.onModel && model ? JSON.stringify(model) : "";
  const publish = base.onModel;
  useEffect(() => {
    if (model && publish) publish(model);
  }, [key]);
  return model;
}

function Lead({ lead }: { lead: PeekModel["lead"] }) {
  if (lead.kind === "bhai") return <Bhai state={lead.state} size={46} label={BHAI_LABEL[lead.state]} />;
  return (
    <span className={styles.kicon}>
      <Icon name={lead.name} size={20} />
    </span>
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

function PeekCard(p: {
  model: PeekModel;
  look: Look;
  onAction: (action: ActionId) => void;
  bodyRef?: Ref<HTMLDivElement>;
  denyRef?: Ref<HTMLButtonElement>;
  thumbSrc?: string;
}) {
  const { model } = p;
  const body = model.body;
  const sub =
    body.kind === "code" && model.sub ? (
      <>
        {PAIR_SUB_HEAD}
        <span className={styles.code}>{body.code}</span>
        {PAIR_SUB_TAIL}
      </>
    ) : (
      model.sub
    );
  return (
    <div
      className={styles.peek}
      data-ui="peek"
      role={model.role === "alertDialog" ? "alertdialog" : "status"}
      aria-label={model.label}
      onFocus={() => p.look.onHold?.(true)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) p.look.onHold?.(false);
      }}
    >
      <div className={styles.head}>
        <Lead lead={model.lead} />
        <div className={styles.who}>
          <b title={model.fullTitle}>{model.title}</b>
          {sub && <span>{sub}</span>}
        </div>
      </div>
      {(body.kind === "text" || body.kind === "link") && (
        <div ref={p.bodyRef} className={styles.body} data-selected={model.kind === "blocked" || undefined}>
          {body.kind === "link" ? (
            <>
              <b className={styles.host}>{body.host}</b>
              {body.rest && <span className={styles.rest}>{body.rest}</span>}
            </>
          ) : (
            <span className={styles.clamp}>{body.text}</span>
          )}
        </div>
      )}
      {body.kind === "thumb" && <img className={styles.thumb} src={p.thumbSrc} alt="" width={120} height={80} decoding="async" />}
      {body.kind === "progress" && (
        <div className={styles.progress}>
          <Progress value={body.value} label={body.label} />
        </div>
      )}
      {model.errors.map((line) => (
        <ErrorLine key={line}>{line}</ErrorLine>
      ))}
      {model.actions.length > 0 && (
        <div className={styles.acts}>
          {model.actions.map((a) => (
            <Button
              key={a.action.kind}
              ref={a.action.kind === "deny" ? p.denyRef : undefined}
              variant={a.variant}
              icon={a.icon ? <Icon name={a.icon} size={16} /> : undefined}
              disabled={a.disabled}
              onClick={() => p.onAction(a.action)}
            >
              {a.label}
            </Button>
          ))}
        </div>
      )}
    </div>
  );
}

function PairPeek({ base }: { base: Base }) {
  const request = base.request!;
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const denyRef = useRef<HTMLButtonElement>(null);
  const model = useModel(base, { busy, error });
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
  if (!model) return null;
  return (
    <PeekCard
      model={model}
      look={base.look}
      denyRef={denyRef}
      onAction={(a) => {
        if (a.kind === "deny") void decide(deny);
        if (a.kind === "allow") void decide(approve);
      }}
    />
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

function ItemPeek({ base }: { base: Base }) {
  const item = base.item!;
  const [copy, setCopy] = useState<CopyState>("idle");
  const [error, setError] = useState("");
  const body = useRef<HTMLDivElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const model = useModel(base, { copy, error });
  const onCopy = async () => {
    clearTimeout(timer.current);
    const ok = await copyText(item.text);
    setCopy(ok ? "done" : "failed");
    if (ok) timer.current = setTimeout(() => setCopy("idle"), COPIED_MS);
    else selectAll(body.current);
  };
  if (!model) return null;
  return (
    <PeekCard
      model={model}
      look={base.look}
      bodyRef={body}
      onAction={async (a) => {
        if (a.kind === "copy" && copy !== "done") await onCopy();
        if (a.kind === "open") {
          const r = await openUrl(item.text.trim());
          setError(r.ok ? "" : r.error);
        }
      }}
    />
  );
}

function FilePeek({ base, onView, thumbFor }: { base: Base; onView?: (id: number) => void; thumbFor?: PeekProps["thumbFor"] }) {
  const item = base.item!;
  const [error, setError] = useState("");
  const model = useModel(base, { error });
  if (!model) return null;
  return (
    <PeekCard
      model={model}
      look={base.look}
      thumbSrc={thumbFor?.(item.id) ?? thumbUrl(item.id)}
      onAction={async (a) => {
        if (a.kind === "showInFolder") {
          const r = await revealFile(item.id);
          setError(r.ok ? "" : r.error);
        }
        if (a.kind === "view") onView?.(item.id);
      }}
    />
  );
}

function NoticePeek({ base }: { base: Base }) {
  const sending = base.sending;
  const [error, setError] = useState("");
  const model = useModel(base, { error });
  if (!model) return null;
  return (
    <PeekCard
      model={model}
      look={base.look}
      onAction={async (a) => {
        if (a.kind === "cancelTransfer" && sending) {
          const r = await cancelFile(sending.id);
          setError(r.ok ? "" : r.error);
        }
      }}
    />
  );
}

export function Peeks({ peek, item, request, toClipboard, receiveDir, sending, showBhai = true, energy = "calm", now, onView, thumbFor, onHold, onModel }: PeekProps) {
  if (!peek) return null;
  const base: Base = { peek, item, request, toClipboard, receiveDir, sending, now: now ?? Date.now(), look: { showBhai, energy, onHold }, onModel };
  if (peek.kind === "pair" && request) return <PairPeek base={base} />;
  if (peek.kind === "notice") return <NoticePeek base={base} />;
  if (peek.kind === "item" && item?.file) return <FilePeek base={base} onView={onView} thumbFor={thumbFor} />;
  if (peek.kind === "item" && item) return <ItemPeek key={item.id} base={base} />;
  return null;
}
