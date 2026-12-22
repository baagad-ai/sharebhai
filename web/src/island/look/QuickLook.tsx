import { useContext, useEffect, useRef, useState } from "react";
import { contentUrl, deleteItems, fileExists, openFile, revealFile, sendFile } from "../api";
import type { PostResult } from "../../pc/api";
import type { FeedItem } from "../../shared/feed";
import { useNow } from "../../shared/useNow";
import { BhaiFace } from "../BhaiFace";
import { sendTargets } from "../cards/cardMenu";
import { extOf, FilesContext, NOW_MS } from "../common";
import { Button, Icon, TargetList, type Target } from "../../ui";
import { lookFacts, lookStage, needsExistsCheck, previewOf } from "./lookLogic";
import styles from "./QuickLook.module.css";

const MISSING_TEXT = "The file is no longer on this PC. Ask the phone to send it again, or delete this item from your history.";

export function QuickLook({ item, onClose }: { item: FeedItem; onClose: () => void }) {
  const ctx = useContext(FilesContext);
  const f = item.file!;
  const now = useNow(NOW_MS);
  const root = useRef<HTMLDivElement>(null);
  const [known, setKnown] = useState<{ id: number; exists: boolean | null } | null>(null);
  const [failedId, setFailedId] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const current = useRef(item.id);
  current.current = item.id;
  const [error, setError] = useState("");
  const [sent, setSent] = useState("");
  const url = ctx.contentFor?.(item.id) ?? contentUrl(item.id);
  const exists = known?.id === item.id ? known.exists : null;
  const loadFailed = failedId === item.id;
  const preview = previewOf(f.mime);
  const stageKind = lookStage({ preview, exists, loadFailed });
  const missing = stageKind === "missing";
  const ext = extOf(f.name);
  const facts = lookFacts(item, { now, receiveDir: ctx.receiveDir });

  useEffect(() => {
    root.current?.focus();
  }, []);

  const check = (id: number) => {
    void fileExists(id).then((e) => {
      if (current.current === id) setKnown({ id, exists: e });
    });
  };

  useEffect(() => {
    if (needsExistsCheck(item)) check(item.id);
  }, [item.id, item.file?.state]);

  const loadFailedFor = () => {
    setFailedId(item.id);
    check(item.id);
  };

  const act = async (p: Promise<PostResult>) => {
    const r = await p;
    setError(r.ok ? "" : r.error);
    return r.ok;
  };

  const targets: Target[] = sendTargets(ctx.devices, true).map((t) => ({
    id: t.id,
    title: t.title,
    sub: t.sub,
    tone: t.tone,
    icon: <Icon name={t.icon} size={20} />,
  }));

  const stage = missing ? (
    <div className={styles.plain} data-ui="look-missing">
      <BhaiFace state="worried" size={72} energy={ctx.energy} show={ctx.showBhai} />
      <b className={styles.name}>{f.name}</b>
      <p className={styles.soft}>{MISSING_TEXT}</p>
      <Button
        variant="danger"
        aria-disabled={busy || undefined}
        onClick={async () => {
          if (busy) return;
          setBusy(true);
          const ok = await act(deleteItems([item.id]));
          setBusy(false);
          if (ok) onClose();
        }}
      >
        Delete from history
      </Button>
    </div>
  ) : stageKind === "cannot" ? (
    <div className={styles.plain} data-ui="look-cannot">
      <span className={styles.badge}>
        <Icon name="file" size={24} />
        {ext && <span className={styles.ext}>{ext}</span>}
      </span>
      <b className={styles.name}>{f.name}</b>
      <p className={styles.soft}>Can't preview this file. Use Open or Show in folder.</p>
    </div>
  ) : preview === "image" ? (
    <img className={styles.media} src={url} alt={f.name} onError={loadFailedFor} />
  ) : preview === "video" ? (
    <video className={styles.media} src={url} controls autoPlay onError={loadFailedFor} />
  ) : preview === "pdf" ? (
    <iframe className={styles.media} title={f.name} src={url} />
  ) : (
    <div className={styles.plain} data-ui="look-plain">
      <span className={styles.badge}>
        <Icon name="file" size={24} />
        {ext && <span className={styles.ext}>{ext}</span>}
      </span>
      <b className={styles.name}>{f.name}</b>
      <p className={styles.soft}>No preview for this type. Use Open or Show in folder.</p>
    </div>
  );

  return (
    <div ref={root} className={styles.look} data-ui="look" role="dialog" aria-label={`Quick look: ${f.name}`} tabIndex={-1}>
      <div className={styles.stage}>{stage}</div>
      <aside className={styles.side}>
        <div className={styles.top}>
          <BhaiFace state="rest" size={36} energy={ctx.energy} show={ctx.showBhai} />
          <span className={styles.close}>
            <Button variant="glass" size="compact" icon={<Icon name="x" size={16} />} onClick={onClose}>
              Close · Esc
            </Button>
          </span>
        </div>
        <h2 className={styles.title}>{f.name}</h2>
        <dl className={styles.facts}>
          {facts.map((fact) => (
            <div key={fact.label} className={styles.fact}>
              <dt>{fact.label}</dt>
              <dd data-mono={fact.mono || undefined}>{fact.value}</dd>
            </div>
          ))}
        </dl>
        {!missing && (
          <>
            <div className={styles.acts}>
              <Button variant="primary" icon={<Icon name="open" size={16} />} onClick={() => void act(openFile(item.id))}>
                Open
              </Button>
              <Button variant="glass" icon={<Icon name="folder" size={16} />} onClick={() => void act(revealFile(item.id))}>
                Show in folder
              </Button>
            </div>
            <section className={styles.send} aria-label="Send to">
              <div className={styles.cap}>Send to</div>
              {targets.length > 0 ? (
                <TargetList
                  label="Send to"
                  layout="column"
                  mode="choose"
                  density="rows"
                  busy={busy}
                  targets={targets}
                  onCancel={onClose}
                  onChoose={(id) => {
                    if (busy) return;
                    const target = targets.find((t) => t.id === id);
                    setBusy(true);
                    void act(sendFile(item.id, id === "all" ? "all" : [id])).then((ok) => {
                      setBusy(false);
                      setSent(ok && target ? `Sent to ${target.title}` : "");
                    });
                  }}
                />
              ) : (
                <p className={styles.soft}>No phones yet. Add a phone, then send this to it.</p>
              )}
              <p className={styles.status} role="status">
                {sent}
              </p>
            </section>
          </>
        )}
        {error && (
          <p className={styles.error} role="alert">
            {error}
          </p>
        )}
      </aside>
    </div>
  );
}
