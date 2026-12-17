import { useEffect, useRef, useState } from "react";
import { fetchSecure, regenerateSecure } from "../../pc/api";
import { useSecureAsk, type AskToSecure } from "./useSecureAsk";
import type { PairedDevice, PcState, SecureSummary } from "../../pc/types";
import { pairedOn, securedSummary } from "../state";
import { Button, Chip, Confirm, Fingerprint, Icon, LinkButton } from "../../ui";
import { AddPhoneTile } from "./PhoneTiles";
import { useCopy } from "./shared";
import aside from "./Aside.module.css";
import phones from "./Phones.module.css";
import styles from "./Security.module.css";

const NO_ADDRESS = "No Wi-Fi address yet. Connect this PC to Wi-Fi.";

export function useSecureInfo(on: boolean) {
  const [info, setInfo] = useState<SecureSummary | null>(null);
  const [failed, setFailed] = useState(false);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (!on) return;
    let live = true;
    void fetchSecure().then((s) => {
      if (!live) return;
      setInfo(s);
      setFailed(!s);
    });
    return () => {
      live = false;
    };
  }, [on, tick]);
  const retry = () => {
    setFailed(false);
    setTick((n) => n + 1);
  };
  return { info, setInfo, failed, retry };
}

function PhoneRow({ d, onAskToSecure }: { d: PairedDevice; onAskToSecure: AskToSecure }) {
  const { ask, start } = useSecureAsk(d.id, onAskToSecure);
  return (
    <li className={styles.row}>
      <span className={d.secure ? styles.ok : styles.amber} aria-hidden="true">
        <Icon name={d.secure ? "lock" : "unlock"} size={20} />
      </span>
      <span className={styles.who}>
        <b>{d.name}</b>
        <span>{d.secure ? "Secured: uses the private address with HTTPS" : "Uses plain HTTP until you secure it"}</span>
        {ask.sent && <span role="status">Check {d.name}. It shows the steps.</span>}
        {ask.error && (
          <span className={styles.error} role="alert">
            {ask.error}
          </span>
        )}
      </span>
      {d.secure ? (
        <Chip tone="ok">Secured</Chip>
      ) : (
        <Button variant="primary" size="compact" icon={<Icon name="lock" size={16} />} busy={ask.busy} onClick={() => void start()}>
          Secure this phone
        </Button>
      )}
    </li>
  );
}

export function SecurityPage({
  pc,
  info,
  failed,
  onRetry,
  onAskToSecure,
  onAddPhone,
  heading,
}: {
  pc: PcState;
  info: SecureSummary | null;
  failed: boolean;
  onRetry: () => void;
  onAskToSecure: AskToSecure;
  onAddPhone?: () => void;
  heading: React.Ref<HTMLHeadingElement>;
}) {
  const [full, setFull] = useState(false);
  const head = (
    <header className={styles.head}>
      <h2 ref={heading} tabIndex={-1}>
        Security
      </h2>
      <span>{securedSummary(pc.devices)}</span>
    </header>
  );
  if (!pc.httpsUrl) {
    return (
      <>
        {head}
        <section className={styles.card}>
          <h3 className={styles.cardTitle}>The secure address is not running</h3>
          <p className={styles.soft}>Phones use plain HTTP on your Wi-Fi until it runs. Quit sharebhai from the tray and open it again.</p>
          {pc.serverWarnings.map((w) => (
            <p key={w} className={styles.soft} role="status">
              {w}
            </p>
          ))}
        </section>
      </>
    );
  }
  if (failed) {
    return (
      <>
        {head}
        <p className={styles.error} role="alert">
          Could not read the certificate details. Choose Try again.
        </p>
        <div>
          <Button variant="glass" size="compact" icon={<Icon name="refresh" size={16} />} onClick={onRetry}>
            Try again
          </Button>
        </div>
      </>
    );
  }
  if (!info) {
    return (
      <>
        {head}
        <p className={styles.soft} role="status">
          Reading the certificate
        </p>
      </>
    );
  }
  return (
    <>
      {head}
      <section className={styles.print} aria-labelledby="sec-print-h">
        <span className={styles.shield} aria-hidden="true">
          <Icon name="shield" size={24} />
        </span>
        <div className={styles.printBody}>
          <b id="sec-print-h" className={styles.heading}>
            This PC&apos;s fingerprint
          </b>
          <p className={styles.soft}>A phone shows the same four groups when it is talking to this PC and nothing in between.</p>
          <Fingerprint value={info.fingerprintShort} />
          <LinkButton aria-expanded={full} onClick={() => setFull(!full)}>
            {full ? "Hide the full fingerprint" : "Show the full fingerprint"}
          </LinkButton>
          {full && <span className={styles.full}>{info.fingerprintSha256}</span>}
        </div>
      </section>
      <section className={styles.card} aria-labelledby="sec-phones-h">
        <h3 id="sec-phones-h" className={styles.cardTitle}>
          Phones
        </h3>
        {pc.devices.length === 0 ? (
          <>
            <p className={styles.row}>No phones yet. Add a phone, then secure it from the phone.</p>
            {onAddPhone && (
              <div className={phones.tiles}>
                <AddPhoneTile picked={false} onAdd={onAddPhone} />
              </div>
            )}
          </>
        ) : (
          <ul className={styles.phones}>
            {pc.devices.map((d) => (
              <PhoneRow key={d.id} d={d} onAskToSecure={onAskToSecure} />
            ))}
          </ul>
        )}
      </section>
      <section className={styles.card} aria-labelledby="sec-why-h">
        <b id="sec-why-h" className={styles.label}>
          Why secure a phone
        </b>
        <p className={styles.soft}>
          On plain HTTP, anyone on your Wi-Fi could read what you send. Securing installs this PC&apos;s own certificate on the phone,
          so only this PC can read it. Nothing goes to the internet.
        </p>
      </section>
    </>
  );
}

export function SecurityAside({
  pc,
  info,
  failed,
  onRetry,
  setInfo,
}: {
  pc: PcState;
  info: SecureSummary | null;
  failed: boolean;
  onRetry: () => void;
  setInfo: (s: SecureSummary) => void;
}) {
  const [asking, setAsking] = useState(false);
  const [advanced, setAdvanced] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [warning, setWarning] = useState("");
  const trigger = useRef<HTMLButtonElement>(null);
  const was = useRef(false);
  const copy = useCopy(info?.httpsUrl ?? "");
  useEffect(() => {
    if (!asking && was.current) trigger.current?.focus();
    was.current = asking;
  }, [asking]);
  if (!pc.httpsUrl) {
    return <p className={aside.empty}>The secure address is not running. Quit sharebhai from the tray and open it again.</p>;
  }
  if (!info && failed) {
    return (
      <>
        <p className={aside.error} role="alert">
          Could not read the certificate. Choose Try again.
        </p>
        <div className={aside.row}>
          <Button variant="glass" size="compact" icon={<Icon name="refresh" size={16} />} onClick={onRetry}>
            Try again
          </Button>
        </div>
      </>
    );
  }
  if (!info) return <p className={aside.empty}>Reading the certificate</p>;
  const makeNew = async () => {
    if (busy) return;
    setBusy(true);
    const r = await regenerateSecure();
    setBusy(false);
    setAsking(false);
    if (!r.ok) {
      setError(r.error);
      return;
    }
    const next = (await r.response.json()) as SecureSummary;
    setInfo(next);
    setWarning(next.warning ?? "");
    setError("");
  };
  return (
    <>
      <h2 className={aside.heading}>Certificate</h2>
      <p className={aside.soft}>Made on this PC. It never leaves it, and it only works for private addresses.</p>
      <dl className={aside.facts}>
        <dt>Made</dt>
        <dd>{pairedOn(info.caCreatedAt)}</dd>
        <dt>Address</dt>
        <dd data-mono={info.hasAddress || undefined}>
          {info.hasAddress ? info.httpsUrl.replace(/\/$/, "") : NO_ADDRESS}
        </dd>
        <dt>Phones</dt>
        <dd>{securedSummary(pc.devices)}</dd>
      </dl>
      <p className={aside.faint}>Secured phones use this address. The others use plain HTTP until you secure them.</p>
      <div className={aside.row}>
        <Button variant="glass" size="compact" icon={<Icon name="copy" size={16} />} disabled={!info.hasAddress} onClick={() => void copy.copy()}>
          {copy.copied ? "Copied" : "Copy address"}
        </Button>
      </div>
      {copy.failed && (
        <p className={aside.status} role="status">
          Could not copy. Select the address and press Ctrl+C.
        </p>
      )}
      {warning && (
        <p className={aside.error} role="alert">
          {warning}
        </p>
      )}
      <div className={aside.push}>
        {error && (
          <p className={aside.error} role="alert">
            {error}
          </p>
        )}
        {asking ? (
          <div className={aside.confirmBox}>
            <Confirm
              question="Make a new certificate?"
              detail="Every secured phone will need to secure again."
              safeLabel="Keep this one"
              riskyLabel="Make new"
              busy={busy}
              onSafe={() => setAsking(false)}
              onRisky={() => void makeNew()}
            />
          </div>
        ) : (
          <details className={styles.advanced} open={advanced} onToggle={(e) => setAdvanced(e.currentTarget.open)}>
            <summary>Advanced</summary>
            <p className={aside.faint}>
              Only if you think this one was copied. Every secured phone will need to secure again.
            </p>
            <div className={aside.row}>
              <Button ref={trigger} variant="danger" size="compact" icon={<Icon name="refresh" size={16} />} onClick={() => setAsking(true)}>
                Make a new certificate
              </Button>
            </div>
          </details>
        )}
      </div>
    </>
  );
}
