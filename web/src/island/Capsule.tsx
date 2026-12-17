import { useEffect, useMemo, useRef, useState } from "react";
import type { PostResult } from "../pc/api";
import type { BhaiEnergy, PairedDevice, PendingRequest, RotatingLine, SendOutcome } from "../pc/types";
import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import { Bhai, BHAI_LABEL, Button, Icon, Progress, nextBlinkDelay, shouldBlink } from "../ui";
import styles from "./Capsule.module.css";
import { useReducedMotion } from "./useReducedMotion";
import {
  capsuleView,
  failedSend,
  itemLabel,
  type CapsuleInput,
  type Reaction,
} from "./capsuleView";
import { ROTATE_MS, currentLine, nextLine, rotatingLine, rotationHeld, type Line, type LineKind } from "./rotatingLine";
import { usePublicFix } from "./PublicFix";
import { PUBLIC_ASKS } from "./publicBlock";

const BLINK_MS = 120;
const CLOCK_MS = 30_000;

export const DEFAULT_ROTATING: RotatingLine = { lastItem: true, phonesHere: true, tips: true, today: false };
const NO_OUTCOME: SendOutcome = { id: 0, kind: "none", text: "", itemId: null };

export interface CapsuleProps {
  feed: FeedItem[];
  devices: PairedDevice[];
  live: boolean;
  loaded: boolean;
  moving?: Transfer[];
  notice?: string;
  onAddPhone?: () => void;
  showBhai?: boolean;
  energy?: BhaiEnergy;
  rotating?: RotatingLine;
  todayCount?: number;
  lastTipAt?: number;
  lastWinkAt?: number;
  sharingOn?: boolean;
  outcome?: SendOutcome;
  pending?: PendingRequest[];
  glance?: Line | null;
  onRetry?: (itemId: number) => Promise<PostResult>;
  reaction?: Reaction | null;
  onTip?: (at: number) => void;
  hold?: { blink?: boolean; line?: LineKind; reaction?: Reaction };
  publicBlocked?: boolean;
}

function useClock(): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), CLOCK_MS);
    return () => clearInterval(t);
  }, []);
  return now;
}

function CapsuleFix() {
  const { fix, onMakePrivate } = usePublicFix();
  const failed = !fix.busy && (fix.result === "declined" || fix.result === "failed");
  return (
    <>
      <Button
        variant="primary"
        size="compact"
        icon={<Icon name="shield" size={16} />}
        busy={fix.busy}
        title={PUBLIC_ASKS}
        aria-describedby="capsule-fix-note"
        onClick={onMakePrivate}
      >
        {failed ? "Try again" : "Make Private"}
      </Button>
      <span id="capsule-fix-note" hidden>
        {failed ? "Windows did not change the network." : PUBLIC_ASKS}
      </span>
    </>
  );
}

export function Capsule(p: CapsuleProps) {
  const now = useClock();
  const reduced = useReducedMotion();
  const reaction = p.reaction ?? p.hold?.reaction ?? null;
  const [blink, setBlink] = useState(!!p.hold?.blink);
  const [kind, setKind] = useState<LineKind | null>(p.hold?.line ?? null);
  const [hover, setHover] = useState(false);
  const [focus, setFocus] = useState(false);
  const [retry, setRetry] = useState<{ itemId: number; busy: boolean; error: string }>({ itemId: 0, busy: false, error: "" });
  const energy = p.energy ?? "calm";
  const showBhai = p.showBhai ?? true;
  const frozen = !!p.hold;
  const last = useMemo(() => [...p.feed].sort((a, b) => b.id - a.id)[0] ?? null, [p.feed]);
  const failed = failedSend(p.outcome ?? NO_OUTCOME, p.feed);
  const lines = useMemo(
    () =>
      rotatingLine({
        now,
        settings: p.rotating ?? DEFAULT_ROTATING,
        last: last ? { label: itemLabel(last), at: last.createdAt } : null,
        devices: p.devices,
        lastTipAt: p.lastTipAt ?? 0,
        todayCount: p.todayCount ?? 0,
      }),
    [now, p.rotating, last, p.devices, p.lastTipAt, p.todayCount],
  );
  const line = currentLine(lines, kind);

  const input: CapsuleInput = {
    loaded: p.loaded,
    live: p.live,
    sharingOn: p.sharingOn ?? true,
    devices: p.devices,
    showBhai,
    energy,
    reducedMotion: reduced,
    blink: false,
    moving: p.moving ?? [],
    pendingNames: (p.pending ?? []).map((r) => r.deviceName),
    failed,
    reaction,
    glance: p.glance ?? null,
    notice: p.notice,
    line,
    last,
    now,
    publicBlocked: !!p.publicBlocked,
  };
  const calm = capsuleView(input);
  const atRest = calm.lead.kind === "bhai" && calm.lead.state === "rest";
  const view = blink && atRest ? capsuleView({ ...input, blink: true }) : calm;
  const retrying = failed && retry.itemId === failed.itemId ? retry : null;

  useEffect(() => {
    if (frozen || !atRest || !shouldBlink("rest", energy, reduced)) return;
    const t = setTimeout(() => setBlink(!blink), blink ? BLINK_MS : nextBlinkDelay(Math.random));
    return () => clearTimeout(t);
  }, [frozen, atRest, energy, reduced, blink]);

  const held = rotationHeld({ hover, focus, transfer: view.transfer, error: view.error });
  const linesRef = useRef(lines);
  linesRef.current = lines;
  const shownKind = line?.kind ?? null;
  const several = lines.length > 1;
  useEffect(() => {
    if (frozen || !view.rotates || held || !several || shownKind === null) return;
    const t = setTimeout(() => setKind(nextLine(linesRef.current, shownKind)?.kind ?? null), ROTATE_MS);
    return () => clearTimeout(t);
  }, [frozen, view.rotates, held, several, shownKind]);

  const tip = view.rotates && line?.kind === "tip";
  const onTip = useRef(p.onTip);
  onTip.current = p.onTip;
  useEffect(() => {
    if (!tip || frozen) return;
    return () => onTip.current?.(Date.now());
  }, [tip, frozen]);

  const text = retrying?.error ? retrying.error : view.text;
  const em = retrying?.error ? undefined : view.em;
  const right = view.right;
  const label = view.lead.kind === "bhai" ? BHAI_LABEL[view.lead.state] : undefined;
  const lineKey = `${view.lead.kind === "bhai" ? "b" : "i"}:${view.rotates ? line?.kind : "state"}:${text}`;

  return (
    <div
      data-ui="capsule"
      className={styles.capsule}
      aria-live={view.rotates ? "off" : "polite"}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      onFocus={() => setFocus(true)}
      onBlur={() => setFocus(false)}
    >
      {view.lead.kind === "bhai" ? (
        <Bhai state={view.lead.state} size={44} label={label} />
      ) : (
        <span className={styles.kicon}>
          <Icon name={view.lead.name} size={16} />
        </span>
      )}
      <span className={styles.line} data-ui="capsule-line" data-tone={retrying?.error ? "bad" : view.tone} data-wrap={retrying?.error ? "" : undefined}>
        <span key={lineKey} className={styles.text} data-rise={view.rotates ? "" : undefined}>
          {text}
          {em && <em className={styles.em}> {em}</em>}
        </span>
      </span>
      {right === "pct" && <span className={styles.pct}>{view.pct}%</span>}
      {right === "retry" && failed && (
        <Button
          size="compact"
          busy={retrying?.busy}
          onClick={async () => {
            if (!p.onRetry) return;
            setRetry({ itemId: failed.itemId, busy: true, error: "" });
            const r = await p.onRetry(failed.itemId);
            setRetry({ itemId: failed.itemId, busy: false, error: r.ok ? "" : r.error });
          }}
        >
          Retry
        </Button>
      )}
      {right === "fix" && <CapsuleFix />}
      {right === "add" && (
        <Button variant="primary" size="compact" icon={<Icon name="plus" size={16} />} onClick={p.onAddPhone}>
          Add your phone
        </Button>
      )}
      {view.pct !== undefined && (
        <span className={styles.bar}>
          <Progress value={view.pct} label="Progress" size="hair" />
        </span>
      )}
    </div>
  );
}
