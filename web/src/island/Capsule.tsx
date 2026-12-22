import { memo, useEffect, useMemo, useRef, useState } from "react";
import type { PostResult } from "../pc/api";
import type { BhaiEnergy, PairedDevice, PendingRequest, SendOutcome } from "../pc/types";
import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import { Bhai, BHAI_LABEL, Button, Icon, Progress, nextBlinkDelay, shouldBlink } from "../ui";
import styles from "./Capsule.module.css";
import { useReducedMotion } from "./useReducedMotion";
import {
  capsuleView,
  failedSend,
  type CapsuleInput,
  type CapsuleView,
  type Glance,
  type Reaction,
} from "./capsuleView";
import { usePublicFix } from "./PublicFix";
import { PUBLIC_ASKS } from "./publicBlock";

const BLINK_MS = 120;

const NO_OUTCOME: SendOutcome = { id: 0, kind: "none", text: "", itemId: null };
const NO_PENDING: PendingRequest[] = [];
const NO_MOVING: Transfer[] = [];

function newestOf(feed: FeedItem[]): FeedItem | null {
  let best: FeedItem | null = null;
  for (const i of feed) if (!best || i.id > best.id) best = i;
  return best;
}

export interface CapsuleProps {
  feed: FeedItem[];
  devices: PairedDevice[];
  live: boolean;
  loaded: boolean;
  moving?: Transfer[];
  notice?: string;
  showBhai?: boolean;
  energy?: BhaiEnergy;
  lastWinkAt?: number;
  sharingOn?: boolean;
  outcome?: SendOutcome;
  pending?: PendingRequest[];
  glance?: Glance | null;
  onRetry?: (itemId: number) => Promise<PostResult>;
  reaction?: Reaction | null;
  hold?: { blink?: boolean; reaction?: Reaction };
  publicBlocked?: boolean;
  onView?: (view: CapsuleView) => void;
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

function CapsuleBase(p: CapsuleProps) {
  const reduced = useReducedMotion();
  const reaction = p.reaction ?? p.hold?.reaction ?? null;
  const [blink, setBlink] = useState(!!p.hold?.blink);
  const [retry, setRetry] = useState<{ itemId: number; busy: boolean; error: string }>({ itemId: 0, busy: false, error: "" });
  const energy = p.energy ?? "calm";
  const showBhai = p.showBhai ?? true;
  const frozen = !!p.hold;
  const last = useMemo(() => newestOf(p.feed), [p.feed]);
  const outcome = p.outcome ?? NO_OUTCOME;
  const failed = useMemo(() => failedSend(outcome, p.feed), [outcome, p.feed]);

  const pendingNames = useMemo(() => (p.pending ?? NO_PENDING).map((r) => r.deviceName), [p.pending]);
  const moving = p.moving ?? NO_MOVING;
  const glance = p.glance ?? null;
  const sharingOn = p.sharingOn ?? true;
  const publicBlocked = !!p.publicBlocked;
  const input: CapsuleInput = useMemo(
    () => ({
      loaded: p.loaded,
      live: p.live,
      sharingOn,
      devices: p.devices,
      showBhai,
      energy,
      reducedMotion: reduced,
      blink: false,
      moving,
      pendingNames,
      failed,
      reaction,
      glance,
      notice: p.notice,
      last,
      publicBlocked,
    }),
    [p.loaded, p.live, sharingOn, p.devices, showBhai, energy, reduced, moving, pendingNames, failed, reaction, glance, p.notice, last, publicBlocked],
  );
  const calm = useMemo(() => capsuleView(input), [input]);
  const atRest = calm.lead.kind === "bhai" && calm.lead.state === "rest";
  const view = useMemo(() => (blink && atRest ? capsuleView({ ...input, blink: true }) : calm), [blink, atRest, input, calm]);
  const retrying = failed && retry.itemId === failed.itemId ? retry : null;
  const onView = useRef(p.onView);
  onView.current = p.onView;
  useEffect(() => {
    onView.current?.(view);
  }, [view]);

  useEffect(() => {
    if (frozen || !atRest || !shouldBlink("rest", energy, reduced)) return;
    const t = setTimeout(() => setBlink(!blink), blink ? BLINK_MS : nextBlinkDelay(Math.random));
    return () => clearTimeout(t);
  }, [frozen, atRest, energy, reduced, blink]);

  const text = retrying?.error ? retrying.error : view.text;
  const em = retrying?.error ? undefined : view.em;
  const right = view.right;
  const label = view.lead.kind === "bhai" ? BHAI_LABEL[view.lead.state] : undefined;
  const lineKey = `${view.lead.kind === "bhai" ? "b" : "i"}:${text}`;

  return (
    <div
      data-ui="capsule"
      className={styles.capsule}
      data-bare={text === "" && right === "none" ? "" : undefined}
      aria-live="polite"
    >
      {view.lead.kind === "bhai" ? (
        <Bhai state={view.lead.state} size={44} label={label} />
      ) : (
        <span className={styles.kicon}>
          <Icon name={view.lead.name} size={16} />
        </span>
      )}
      {view.phones > 0 && (
        <span
          className={styles.phones}
          data-ui="capsule-phones"
          role="img"
          aria-label={view.phones === 1 ? "1 phone connected" : `${view.phones} phones connected`}
        >
          <Icon name="phone" size={16} />
          {view.phones > 1 && <span className={styles.count}>{view.phones}</span>}
        </span>
      )}
      {text !== "" && (
        <span className={styles.line} data-ui="capsule-line" data-tone={retrying?.error ? "bad" : view.tone} data-wrap={retrying?.error ? "" : undefined}>
          <span key={lineKey} className={styles.text}>
            {text}
            {em && <em className={styles.em}> {em}</em>}
          </span>
        </span>
      )}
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
      {view.pct !== undefined && (
        <span className={styles.bar}>
          <Progress value={view.pct} label="Progress" size="hair" />
        </span>
      )}
    </div>
  );
}

export const Capsule = memo(CapsuleBase);
