import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { LinkButton } from "../ui";
import { copyText } from "../pc/clipboard";
import { approve, deny, fetchSecure, refreshPairing, type PostResult } from "../pc/api";
import type { PcState, PendingRequest } from "../pc/types";
import { allowFirewall, fetchFirewall, makeNetworkPrivate, openFirewallSettings, openLan, pickReceiveDir } from "./api";
import {
  connectedName,
  firewallDelay,
  firewallView,
  publicBlocksQr,
  qrExpired,
  shortAddress,
  type ElevateResult,
  type Firewall,
  type Fix,
  type FwState,
  type NetworkKind,
} from "./setupRules";
import { ConnectedScreen, FirewallScreen, QrScreen, RequestScreen, WelcomeScreen } from "./SetupScreens";
import { shortDir } from "./state";
import "./firstrun.css";

/** Moves keyboard focus to a heading each time `key` changes (no ring: it is not a control). */
export function useStepFocus(key: string) {
  const ref = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    ref.current?.focus({ preventScroll: true });
  }, [key]);
  return ref;
}

/**
 * Asks the PC what the firewall says, every 1.5 s while `active` and at once
 * when `nonce` changes. `answered` counts finished asks; `failed` is whether
 * the latest one got no answer.
 */
function useFirewall(active: boolean, nonce: number) {
  const [fw, setFw] = useState<Firewall | null>(null);
  const [asked, setAsked] = useState({ answered: 0, failed: false });
  useEffect(() => {
    if (!active) return;
    let dead = false;
    let unchanged = 0;
    let last = "";
    let timer: ReturnType<typeof setTimeout> | undefined;
    const ask = async () => {
      clearTimeout(timer);
      if (document.visibilityState === "visible") {
        const r = await fetchFirewall();
        if (dead) return;
        setAsked((a) => ({ answered: a.answered + 1, failed: !r }));
        if (r) {
          const next = { state: r.state as FwState, network: r.network as NetworkKind, publicAllowed: r.publicAllowed };
          setFw((cur) => (cur && cur.state === next.state && cur.network === next.network && cur.publicAllowed === next.publicAllowed ? cur : next));
        }
        const key = r ? `${r.state}|${r.network}|${r.publicAllowed}` : "none";
        unchanged = key === last ? unchanged + 1 : 0;
        last = key;
      }
      timer = setTimeout(ask, firewallDelay(unchanged));
    };
    const onVisible = () => document.visibilityState === "visible" && void ask();
    document.addEventListener("visibilitychange", onVisible);
    void ask();
    return () => {
      dead = true;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [active, nonce]);
  return { fw, ...asked };
}

function useFix(run: () => Promise<ElevateResult>, after: () => void) {
  const [fix, setFix] = useState<Fix>({ busy: false, result: null });
  const busy = useRef(false);
  const start = async () => {
    if (busy.current) return;
    busy.current = true;
    setFix({ busy: true, result: null });
    const result = await run();
    busy.current = false;
    setFix({ busy: false, result });
    after();
  };
  return { fix, start };
}

function useRecheckOnFocus(active: boolean, recheck: () => void) {
  const latest = useRef(recheck);
  latest.current = recheck;
  useEffect(() => {
    if (!active) return;
    const onFocus = () => latest.current();
    const onVisible = () => document.visibilityState === "visible" && latest.current();
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [active]);
}

const MIN_CHECK_MS = 700;

/** Check again: busy for a moment, then `checked` stays true until the step changes. */
function useRecheck(answered: number, onCheck: () => void) {
  const [run, setRun] = useState<{ from: number; at: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const [checked, setChecked] = useState(false);
  useEffect(() => {
    if (!run || answered <= run.from) return;
    const wait = Math.max(0, MIN_CHECK_MS - (Date.now() - run.at));
    const t = setTimeout(() => {
      setBusy(false);
      setChecked(true);
      setRun(null);
    }, wait);
    return () => clearTimeout(t);
  }, [run, answered]);
  const start = () => {
    if (busy) return;
    setBusy(true);
    setRun({ from: answered, at: Date.now() });
    onCheck();
  };
  return { busy, checked, start };
}

function useQrExpired(expiresAt: number, active: boolean): boolean {
  const [expired, setExpired] = useState(() => qrExpired(expiresAt, Date.now()));
  useEffect(() => {
    if (!active) return;
    const left = expiresAt - Date.now();
    setExpired(qrExpired(expiresAt, Date.now()));
    if (expiresAt <= 0 || left <= 0) return;
    const t = setTimeout(() => setExpired(true), left);
    return () => clearTimeout(t);
  }, [expiresAt, active]);
  return expired;
}

export function RequestStep({
  request,
  onApprove = approve,
  onDeny = deny,
  chrome,
}: {
  request: PendingRequest;
  onApprove?: (id: string) => Promise<PostResult>;
  onDeny?: (id: string) => Promise<PostResult>;
  chrome: { headingRef?: React.Ref<HTMLHeadingElement>; onSkipSetup?: () => void; framed?: boolean };
}) {
  const [busy, setBusy] = useState<"allow" | "deny" | null>(null);
  const [error, setError] = useState("");
  const decide = async (which: "allow" | "deny", action: (id: string) => Promise<PostResult>) => {
    if (busy) return;
    setBusy(which);
    setError("");
    const r = await action(request.id);
    if (!r.ok) {
      setBusy(null);
      setError(r.error);
    }
  };
  return (
    <RequestScreen
      {...chrome}
      request={request}
      error={error}
      busy={busy}
      onAllow={() => void decide("allow", onApprove)}
      onDeny={() => void decide("deny", onDeny)}
    />
  );
}

function useFingerprint(): string | null {
  const [short, setShort] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    void fetchSecure().then((s) => live && setShort(s?.fingerprintShort ?? null));
    return () => {
      live = false;
    };
  }, []);
  return short;
}

/**
 * The firewall step and then the QR. Used by the first-run setup (`framed`)
 * and by the panel's "Add a phone". Nothing here opens the network address
 * until Continue is pressed, so Windows never asks before the explanation.
 */
export function AddPhone({
  pc,
  onDone,
  onSkip,
  onStep,
  framed = false,
}: {
  pc: PcState;
  onDone: () => void;
  onSkip?: () => void;
  onStep?: (step: string) => void;
  framed?: boolean;
}) {
  const [phase, setPhase] = useState<"firewall" | "qr">(pc.lan.open ? "qr" : "firewall");
  const [opened, setOpened] = useState(pc.lan.open);
  const [error, setError] = useState<string | null>(null);
  const [allowPublic, setAllowPublic] = useState(false);
  const [nonce, setNonce] = useState(0);
  const [baseline] = useState<ReadonlySet<string>>(() => new Set(pc.devices.map((d) => d.id)));
  const { fw, answered, failed } = useFirewall(phase === "firewall", nonce);
  const bump = () => setNonce((n) => n + 1);
  const recheck = useRecheck(answered, bump);
  useRecheckOnFocus(phase === "firewall", bump);
  const fwFix = useFix(allowFirewall, bump);
  const netFix = useFix(makeNetworkPrivate, bump);
  const view = firewallView({ opened, asked: answered > 0, error, fw, allowPublic });
  const expired = useQrExpired(pc.pairingExpiresAt, phase === "qr");
  const name = connectedName(pc.devices, baseline);
  const request = pc.pending[0];
  const step =
    phase === "firewall" ? `fw-${view === "failed" ? "explain" : view === "skip" ? "checking" : view}` : name ? "connected" : request ? "request" : "qr";
  const heading = useStepFocus(request ? `${step}-${request.id}` : step);
  const [copied, setCopied] = useState(false);
  const [actionError, setActionError] = useState("");
  const [refreshError, setRefreshError] = useState("");
  const copyTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const fingerprint = useFingerprint();

  useLayoutEffect(() => {
    onStep?.(step);
  }, [step, onStep]);

  const skipping = useRef(false);
  useEffect(() => {
    if (phase !== "firewall" || view !== "skip" || skipping.current) return;
    skipping.current = true;
    void openLan(allowPublic).then((r) => {
      skipping.current = false;
      if (r.ok) {
        setOpened(true);
        setPhase("qr");
      } else setError(r.error);
    });
  }, [phase, view, allowPublic]);

  useEffect(() => {
    if (phase === "firewall" && view === "allowed") {
      const t = setTimeout(() => setPhase("qr"), 900);
      return () => clearTimeout(t);
    }
  }, [phase, view]);

  useEffect(() => {
    if (!pc.lan.open) return;
    let dead = false;
    void fetchFirewall().then((r) => {
      if (dead || !publicBlocksQr(r?.network as NetworkKind | undefined, !!r?.publicAllowed)) return;
      setOpened(false);
      setPhase("firewall");
    });
    return () => {
      dead = true;
    };
  }, []);

  useEffect(() => () => clearTimeout(copyTimer.current), []);

  const proceed = async () => {
    setError(null);
    const r = await openLan(allowPublic);
    if (r.ok) setOpened(true);
    else setError(r.error);
  };

  const openSettings = async (open: () => Promise<PostResult>) => {
    const r = await open();
    setActionError(r.ok ? "" : r.error);
  };

  const chrome = { headingRef: heading, onSkipSetup: framed ? onSkip : undefined, framed };

  if (phase === "firewall") {
    return (
      <FirewallScreen
        {...chrome}
        view={view}
        error={error}
        check={{ busy: recheck.busy, checked: recheck.checked, failed }}
        actionError={actionError}
        onContinue={proceed}
        onSkipStep={onSkip}
        onContinueAnyway={() => setPhase("qr")}
        onOpenFirewall={() => void openSettings(openFirewallSettings)}
        onAllowFirewall={() => void fwFix.start()}
        onMakePrivate={() => void netFix.start()}
        fix={view === "public" ? netFix.fix : fwFix.fix}
        onCheckAgain={recheck.start}
        onAllowPublic={() => setAllowPublic(true)}
        onPhoneConnects={() => setPhase("qr")}
      />
    );
  }

  if (name) {
    return <ConnectedScreen framed={framed} name={name} fingerprint={fingerprint} onDone={onDone} headingRef={heading} />;
  }

  if (request) {
    return <RequestStep key={request.id} request={request} chrome={chrome} />;
  }

  return (
    <QrScreen
      {...chrome}
      src={`/pc/api/qr.svg?v=${pc.pairingExpiresAt}`}
      address={shortAddress(pc.lanUrl)}
      expired={expired}
      copied={copied}
      error={refreshError}
      onCopy={async () => {
        setCopied(await copyText(pc.pairUrl));
        clearTimeout(copyTimer.current);
        copyTimer.current = setTimeout(() => setCopied(false), 1400);
      }}
      onNewCode={async () => {
        const r = await refreshPairing();
        setRefreshError(r.ok ? "" : r.error);
      }}
      onSkipStep={onSkip}
    />
  );
}

export function SaveFolder({ dir }: { dir: string }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  return (
    <p className="fr-soft fr-folder">
      <span>
        Files from your phone save to <span className="fr-mono" title={dir}>{shortDir(dir)}</span>.
      </span>
      <LinkButton
        disabled={busy}
        onClick={async () => {
          setBusy(true);
          const r = await pickReceiveDir();
          setBusy(false);
          setError(r.ok ? "" : r.error);
        }}
      >
        Change
      </LinkButton>
      {error && (
        <span className="fr-error" role="alert">
          {error} Choose Change to pick another folder.
        </span>
      )}
    </p>
  );
}

export function Setup({
  pc,
  onFinish,
  onDone,
  onStep,
}: {
  pc: PcState;
  onFinish: () => void;
  onDone?: () => void;
  onStep?: (s: string) => void;
}) {
  const [welcome, setWelcome] = useState(true);
  const heading = useStepFocus(welcome ? "welcome" : "flow");
  const report = useCallback(
    (s: string) => {
      onStep?.(s);
    },
    [onStep],
  );
  useLayoutEffect(() => {
    if (welcome) report("welcome");
  }, [welcome, report]);
  return welcome ? (
    <WelcomeScreen
      headingRef={heading}
      onSkipSetup={onFinish}
      folder={<SaveFolder dir={pc.receiveDir} />}
      onStart={() => setWelcome(false)}
    />
  ) : (
    <AddPhone framed pc={pc} onDone={onDone ?? onFinish} onSkip={onFinish} onStep={report} />
  );
}
