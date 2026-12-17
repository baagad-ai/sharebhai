import { useEffect, useRef, useState } from "react";
import { revoke } from "../../pc/api";
import type { FeedItem } from "../../shared/feed";
import type { PairedDevice } from "../../pc/types";
import { ago, kindOf, pairedOn, recentFrom } from "../state";
import { Button, Chip, Confirm, Icon, Notice } from "../../ui";
import { groupFingerprint } from "../../ui/Fingerprint/group";
import { PhoneBody } from "./PhoneTiles";
import { PhoneName } from "./PhoneName";
import { useFingerprint } from "./shared";
import { useSecureAsk, type AskToSecure } from "./useSecureAsk";
import aside from "./Aside.module.css";

export function PhoneDetail({ d, feed, now, onAskToSecure }: { d: PairedDevice; feed: FeedItem[]; now: number; onAskToSecure: AskToSecure }) {
  const recent = recentFrom(feed, d.name, 4);
  const { ask, start } = useSecureAsk(d.id, onAskToSecure);
  const fingerprint = useFingerprint();
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [editing, setEditing] = useState(false);
  const [error, setError] = useState("");
  const trigger = useRef<HTMLButtonElement>(null);
  const asked = useRef(false);
  useEffect(() => {
    setConfirm(false);
    setError("");
  }, [d.id]);
  useEffect(() => {
    if (!confirm && asked.current) trigger.current?.focus();
    asked.current = confirm;
  }, [confirm]);
  const unpair = async () => {
    if (busy) return;
    setBusy(true);
    const r = await revoke(d.id);
    setBusy(false);
    if (!r.ok) {
      setConfirm(false);
      setError(r.error);
    }
  };
  const code = fingerprint ? groupFingerprint(fingerprint).join(" ") : null;
  return (
    <>
      <div className={aside.stage} data-glow={d.connected || undefined} data-compact={editing || undefined}>
        <PhoneBody d={d} big compact={editing} />
      </div>
      <PhoneName d={d} onEditing={setEditing} />
      {!editing && (
        <>
      <div className={aside.chips}>
        <Chip tone={d.connected ? "ok" : "away"} dot>
          {d.connected ? "Here now" : "Away"}
        </Chip>
        <Chip tone={d.secure ? "ok" : "warn"}>
          <Icon name={d.secure ? "lock" : "unlock"} size={16} />
          {d.secure ? "Secured" : "Not secured"}
        </Chip>
      </div>
      <dl className={aside.facts}>
        <dt>Right now</dt>
        <dd>{d.connected ? "sharebhai is open on it" : "sharebhai is not open on it"}</dd>
        <dt>Connection</dt>
        <dd>{d.secure ? "Private address with HTTPS" : "Plain HTTP on your Wi-Fi"}</dd>
        <dt>Paired</dt>
        <dd>{pairedOn(d.connectedAt)}</dd>
      </dl>
        </>
      )}
      {!d.secure && (
        <>
          <Notice tone="warn" icon={<Icon name="unlock" size={20} />} title="Not secured">
            It uses plain HTTP, so anyone on your Wi-Fi could read what it sends.
          </Notice>
          <section className={aside.secure} aria-label="Secure this phone">
            <Button
              variant={d.connected ? "primary" : "glass"}
              size="compact"
              icon={<Icon name="lock" size={16} />}
              busy={ask.busy}
              onClick={() => void start()}
            >
              Secure this phone
            </Button>
            {ask.sent && (
              <p className={aside.soft} role="status">
                Check {d.name}. It shows the steps.
              </p>
            )}
            {ask.error && (
              <p className={aside.error} role="alert">
                {ask.error}
              </p>
            )}
            <p className={aside.caption}>Or on the phone</p>
            <ol className={aside.steps}>
              <li>Open sharebhai on the phone and tap the status at the top.</li>
              <li>
                Tap <b>Secure this device</b>.
              </li>
              <li>
                {code ? (
                  <>
                    Check it shows <span className={aside.mono}>{code}</span>
                  </>
                ) : (
                  "Check it shows the fingerprint on the Security page."
                )}
              </li>
            </ol>
          </section>
        </>
      )}
      {!editing && (
      <section aria-label={`Recent from ${d.name}`}>
        <p className={aside.caption}>Recent from {d.name}</p>
        {recent.length === 0 ? (
          <p className={aside.faint}>Nothing from {d.name} yet. Share text or a file from {d.name}; it shows here.</p>
        ) : (
          <ul className={aside.recent}>
            {recent.map((i) => (
              <li key={i.id}>
                <Icon name={i.file ? "file" : kindOf(i) === "link" ? "link" : "text"} size={16} />
                <span>{i.file ? i.file.name : i.text}</span>
                <time>{ago(i.createdAt, now)}</time>
              </li>
            ))}
          </ul>
        )}
      </section>
      )}
      <div className={aside.push}>
        {error && (
          <p className={aside.error} role="alert">
            {error}
          </p>
        )}
        {confirm ? (
          <div className={aside.confirmBox}>
            <Confirm
              question={`Remove ${d.name}?`}
              detail="It will need to scan the code on this PC again to reconnect."
              safeLabel="Keep"
              riskyLabel="Remove"
              busy={busy}
              onSafe={() => setConfirm(false)}
              onRisky={() => void unpair()}
            />
          </div>
        ) : (
          <div className={aside.row}>
            <Button ref={trigger} variant="danger" size="compact" icon={<Icon name="trash" size={16} />} onClick={() => setConfirm(true)}>
              Remove this phone
            </Button>
          </div>
        )}
      </div>
    </>
  );
}
