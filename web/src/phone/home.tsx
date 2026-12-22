import { Suspense, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { copyViaCommand } from "../shared/copy";
import type { FeedItem } from "../shared/feed";
import { LazySlot } from "../shared/LazySlot";
import { useNow } from "../shared/useNow";
import { Bhai, BHAI_LABEL, Button, Field, FilterChips, Icon, IconButton, Notice } from "../ui";
import { useAutoRead, type AutoRead } from "./autoRead";
import { FeedCard, UploadCard, type CardState } from "./cards";
import { Composer } from "./dock";
import { filterItems, headerFace, isBooting, hintOnce, noMatches, REVEAL_FIRST, revealFocusTarget, revealLimit, revealMore, secureAskOpens, type KindFilter, type Reveal } from "./logic";
import { canSend } from "./pairing";
import { RevealMore } from "./RevealMore";
import { ConnSheet, SecuredElsewhere, SecureFlow } from "./lazyScreens";
import type { SecureState } from "./secureInfo";
import { loadFlow, wasSecured, type FlowState } from "./secureFlow";
import { Body, Center, Foot, Heading, HTTPS_CHIP, HTTP_CHIP, Lead, Screen, Stack } from "./Shell";
import { useInstall } from "./useInstall";
import { useTrust } from "./useTrust";
import type { Session } from "./useSession";
import styles from "./home.module.css";

const AUTO_BLOCKED = "The browser blocked reading your clipboard. Tap the status at the top to turn automatic sending off, or allow it in this site's settings.";
const HINT = "Plain HTTP can't read your clipboard. Press and hold in the box, then choose Paste.";
const FEED_CARD_ESTIMATE_PX = 144;
const PHONE_EAGER_SLOTS = 6;
const PHONE_MARGIN_PX = 150;
const NO_CLIPBOARD = "Your clipboard has no text.";

export interface HomeSeed {
  searching?: boolean;
  q?: string;
  filter?: KindFilter;
  sheet?: boolean;
  offer?: boolean;
  composing?: boolean;
  hint?: boolean;
  paste?: string;
  secure?: boolean;
  now?: number;
  states?: Record<number, CardState>;
  auto?: AutoRead;
  clip?: boolean;
}

const FILTERS = [
  { id: "all", label: "All" },
  { id: "text", label: "Text" },
  { id: "link", label: "Links" },
  { id: "photo", label: "Photos" },
  { id: "file", label: "Files" },
];

function Offer({ text, children }: { text: string; children: ReactNode }) {
  return (
    <div className={styles.offer} role="group" aria-label={text}>
      <p>{text}</p>
      <div className={styles.acts}>{children}</div>
    </div>
  );
}

export function HomeScreen({ session, secureState, seed = {} }: { session: Session; secureState: SecureState; seed?: HomeSeed }) {
  const { state, items, progress, uploads, send, sendFiles, cancelUpload, resendUpload, removeUpload, clearUploads, download, problem } = session;
  const connected = canSend(state);
  const away = state.phase === "reconnecting";
  const booting = isBooting(state.phase);
  const name = state.phase === "connected" ? state.name : "this phone";
  const secure = seed.secure ?? location.protocol === "https:";
  const clock = useNow(60_000);
  const now = seed.now ?? clock;
  const [text, setText] = useState("");
  const [searching, setSearching] = useState(seed.searching ?? false);
  const [q, setQ] = useState(seed.q ?? "");
  const [filter, setFilter] = useState<KindFilter>(seed.filter ?? "all");
  const [states, setStates] = useState<Record<number, CardState>>(seed.states ?? {});
  const [hint, setHint] = useState(seed.hint ?? false);
  const [sheet, setSheet] = useState(seed.sheet ?? false);
  const [reveal, setReveal] = useState<Reveal>({ scope: "", limit: REVEAL_FIRST });
  const [focusId, setFocusId] = useState<number | null>(null);
  const sheetSeen = useRef(false);
  if (sheet) sheetSeen.current = true;
  const [composing, setComposing] = useState(seed.composing ?? false);
  const [secureOpen, setSecureOpen] = useState(false);
  const [resume, setResume] = useState<FlowState | null>(null);
  const [stay, setStay] = useState(false);
  const [note, setNote] = useState("");
  const [paste, setPaste] = useState(seed.paste ?? "");
  const resumeChecked = useRef(false);
  const touched = useRef(false);
  const picker = useRef<HTMLInputElement>(null);
  const install = useInstall(secure);
  const info = secureState.info;
  const jump = !secure && info !== null && wasSecured(localStorage);
  const jumpTrust = useTrust(info?.httpsUrl, jump, false);
  const clip = seed.clip ?? (typeof navigator.clipboard !== "undefined" && typeof navigator.clipboard.readText === "function");
  const liveAuto = useAutoRead(items, connected, send);
  const auto = seed.auto ?? liveAuto;
  const offer = seed.offer ?? (auto.available && auto.pref === null && connected);

  const touch = useCallback(() => {
    if (touched.current) return;
    touched.current = true;
    if (hintOnce(localStorage, secure)) setHint(true);
  }, [secure]);

  const doSend = () => {
    if (send(text)) setText("");
  };

  const doPaste = async () => {
    if (!clip) {
      setPaste(NO_CLIPBOARD);
      setHint(true);
      document.querySelector<HTMLTextAreaElement>('[data-ui="dock"] textarea')?.focus();
      return;
    }
    try {
      const t = await navigator.clipboard.readText();
      if (!t.trim()) return setPaste(NO_CLIPBOARD);
      setPaste("");
      setText((cur) => (cur ? `${cur}\n${t}` : t));
    } catch {
      setPaste("The browser did not allow reading the clipboard. Tap Paste again and choose Allow.");
    }
  };

  const reportCopied = useRef(session.reportCopied);
  reportCopied.current = session.reportCopied;
  const downloadFile = useRef(download);
  downloadFile.current = download;
  const copy = useCallback((item: FeedItem) => {
    const mark = (s: CardState) => setStates((cur) => ({ ...cur, [item.id]: s }));
    if (copyViaCommand(item.text)) {
      reportCopied.current(item);
      mark("copied");
      setTimeout(() => mark("idle"), 1600);
    } else {
      mark("selected");
    }
  }, []);
  const downloadItem = useCallback((id: number) => void downloadFile.current(id).then(setNote), []);

  useEffect(() => {
    const id = Object.entries(states).find(([, s]) => s === "selected")?.[0];
    if (!id) return;
    const el = document.querySelector(`[data-id="${id}"] [data-text]`);
    if (!el) return;
    const range = document.createRange();
    range.selectNodeContents(el);
    const sel = window.getSelection();
    sel?.removeAllRanges();
    sel?.addRange(range);
  }, [states]);

  useEffect(() => {
    if (secure || !info || resumeChecked.current) return;
    resumeChecked.current = true;
    const saved = loadFlow(localStorage, info.fingerprintShort, Date.now());
    if (saved) {
      setResume(saved);
      setSecureOpen(true);
    }
  }, [secure, info]);

  const handledAsk = useRef(0);
  useEffect(() => {
    if (session.secureAsk === handledAsk.current) return;
    handledAsk.current = session.secureAsk;
    const open = secureAskOpens({ secure, hasInfo: !!info });
    if (open === "flow") setSecureOpen(true);
    if (open === "sheet") setSheet(true);
  }, [session.secureAsk, secure, info]);

  const sorted = useMemo(() => [...items].sort((a, b) => b.createdAt - a.createdAt), [items]);
  const shown = useMemo(() => filterItems(sorted, searching ? q : "", searching ? filter : "all"), [sorted, searching, q, filter]);
  const scope = searching ? `${q}|${filter}` : "";
  const limit = revealLimit(reveal, scope);
  const more = useCallback(
    (focus: boolean) => {
      if (focus) setFocusId(revealFocusTarget(shown.map((i) => i.id), limit));
      setReveal((r) => revealMore(r, scope));
    },
    [scope, shown, limit],
  );
  useEffect(() => {
    if (focusId === null) return;
    document.querySelector<HTMLElement>(`[data-id="${focusId}"]`)?.focus();
    setFocusId(null);
  }, [focusId]);
  const visibleUploads = uploads.slice(-8);
  const sending = uploads.some((u) => u.status === "sending");
  const selected = Object.values(states).includes("selected");
  const empty = connected && items.length === 0 && visibleUploads.length === 0 && !searching && !composing;

  if (jump && jumpTrust.trust === "yes" && !stay)
    return (
      <Suspense fallback={null}>
        <SecuredElsewhere onStay={() => setStay(true)} />
      </Suspense>
    );
  if (secureOpen && info)
    return (
      <Suspense fallback={null}>
        <SecureFlow info={info} initial={resume} onClose={() => setSecureOpen(false)} />
      </Suspense>
    );

  const face = headerFace({ away, sending, empty });
  const label = booting ? "Connecting to your PC" : away ? "Can't reach your PC" : `Connected as ${name}`;
  const chip = secure ? HTTPS_CHIP : HTTP_CHIP;
  const onFiles = (files: File[]) => sendFiles(files);

  const offers = (
    <>
      {offer && (
        <Offer text="Send what you copy on this phone to your PC when you open sharebhai?">
          <Button size="touch" variant="quiet" onClick={() => auto.setOn(false)}>
            Not now
          </Button>
          <Button size="touch" variant="primary" onClick={auto.allow}>
            Allow
          </Button>
        </Offer>
      )}
      {install.offer && (
        <Offer text="Install sharebhai as an app? It opens full screen from your home screen and tells you when your PC is out of reach.">
          <Button size="touch" variant="quiet" onClick={install.dismiss}>
            Not now
          </Button>
          <Button size="touch" variant="primary" onClick={() => void install.run()}>
            Install as app
          </Button>
        </Offer>
      )}
    </>
  );

  const sheetEl = sheetSeen.current && (
    <Suspense fallback={null}>
      <ConnSheet
        open={sheet}
        name={name}
        host={location.hostname}
        secure={secure}
        secureState={secureState}
        install={install}
        auto={auto}
        canReadClipboard={clip}
        send={send}
        onClose={() => setSheet(false)}
        onSecure={() => {
          setSheet(false);
          setResume(null);
          setSecureOpen(true);
        }}
      />
    </Suspense>
  );

  if (empty) {
    return (
      <>
        <Screen face={face} label={label} chip={chip} dim={away} onTap={() => setSheet(true)}>
          <Body>
            <div className={styles.corner}>
              <IconButton label="Search history" size="touch" onClick={() => setSearching(true)}>
                <Icon name="search" />
              </IconButton>
            </div>
            <Center top="empty">
              <Bhai state="happy" size={120} label={BHAI_LABEL.happy} />
              <Heading>You are connected</Heading>
              <Lead>Anything you copy on your PC appears here, and anything you send from this phone shows on the island.</Lead>
              <Stack>
                <Button size="touch" variant="primary" wide icon={<Icon name="text" size={16} />} onClick={() => setComposing(true)}>
                  Send your first text
                </Button>
                <Button size="touch" variant="glass" wide icon={<Icon name="file" size={16} />} onClick={() => picker.current?.click()}>
                  Send a file
                </Button>
              </Stack>
            </Center>
            {(offer || install.offer) && <Foot>{offers}</Foot>}
            <input
              ref={picker}
              type="file"
              multiple
              hidden
              onChange={(e) => {
                onFiles(Array.from(e.target.files ?? []));
                e.target.value = "";
              }}
            />
          </Body>
        </Screen>
        {sheetEl}
      </>
    );
  }

  const none = searching && shown.length === 0 ? noMatches(q, items.length) : null;
  const dock = (
    <Composer
      value={text}
      onChange={setText}
      onSend={doSend}
      onFiles={onFiles}
      onPaste={() => void doPaste()}
      onTouch={touch}
      enabled={connected}
      autoFocus={composing && items.length === 0}
      hint={!secure && (hint || paste) ? HINT : undefined}
      problem={problem || paste || (auto.pref === "on" && auto.blocked ? AUTO_BLOCKED : "") || undefined}
    />
  );

  if (booting) {
    return (
      <>
        <Screen face={face} label={label} chip={chip} dim onTap={() => setSheet(true)} dock={dock}>
          <Body tight>
            <p className={styles.soft} role="status">
              Connecting to your PC.
            </p>
          </Body>
        </Screen>
        {sheetEl}
      </>
    );
  }

  return (
    <>
      <Screen face={face} label={label} chip={chip} dim={away} onTap={() => setSheet(true)} dock={searching ? undefined : dock}>
        <Body tight>
          {offers}
          {away && (
            <Notice tone="warn" title="Can't reach your PC" icon={<Icon name="wifi" />}>
              Wake your PC or join its Wi-Fi. This page reconnects on its own. Your history below is still here, but sending is paused until it does.
            </Notice>
          )}
          {selected && (
            <Notice tone="info" title="Selected, tap Copy" icon={<Icon name="hand" />}>
              This browser didn't let the page copy by itself. The text is selected: tap Copy in the menu that appears, or press and hold it.
            </Notice>
          )}
          {note && (
            <Notice tone="warn" title="Couldn't download" icon={<Icon name="alert" />}>
              {note}
            </Notice>
          )}
          {visibleUploads.length > 0 && (
            <>
              <div className={styles.psec}>
                <h2>Sending to your PC</h2>
                {visibleUploads.every((u) => u.status !== "sending" && u.status !== "queued") && (
                  <span className={styles.push}>
                    <Button size="touch" variant="quiet" onClick={clearUploads}>
                      Clear
                    </Button>
                  </span>
                )}
              </div>
              <div className={styles.feed}>
                {visibleUploads.map((u) => (
                  <UploadCard key={u.key} u={u} onCancel={() => cancelUpload(u.key)} onResend={() => resendUpload(u.key)} onDismiss={() => removeUpload(u.key)} />
                ))}
              </div>
            </>
          )}
          {searching ? (
            <>
              <div className={styles.searchRow}>
                <Field
                  label="Search history"
                  hideLabel
                  size="touch"
                  pill
                  leading={<Icon name="search" size={16} />}
                  value={q}
                  autoFocus
                  enterKeyHint="search"
                  placeholder="Search text, links and files"
                  onChange={(e) => setQ(e.target.value)}
                />
                <IconButton
                  label="Close search"
                  kind="glass"
                  size="touch"
                  onClick={() => {
                    setSearching(false);
                    setQ("");
                    setFilter("all");
                  }}
                >
                  <Icon name="x" />
                </IconButton>
              </div>
              <FilterChips label="Show" size="touch" options={FILTERS} value={filter} onChange={(id) => setFilter(id as KindFilter)} />
              <div className={styles.psec}>
                <h2>{shown.length === 1 ? "1 match" : `${shown.length} matches`}</h2>
              </div>
            </>
          ) : items.length === 0 && visibleUploads.length > 0 ? null : (
            <div className={styles.psec}>
              <h2>Recent</h2>
              <em>{`${items.length} ${items.length === 1 ? "item" : "items"}`}</em>
              <span className={styles.push}>
                <IconButton label="Search history" size="touch" onClick={() => setSearching(true)}>
                  <Icon name="search" />
                </IconButton>
              </span>
            </div>
          )}
          {!searching && items.length === 0 && visibleUploads.length === 0 && (
            <p className={styles.soft}>
              {away ? "Nothing here yet. Check that your PC is on and on the same Wi-Fi. Sending starts again when it answers." : "Nothing sent yet. Type below, or tap Files."}
            </p>
          )}
          <div className={styles.feed}>
            {shown.slice(0, limit).map((item, i) => (
              <LazySlot key={item.id} index={i} estimate={FEED_CARD_ESTIMATE_PX} eager={item.id === focusId ? i + 1 : PHONE_EAGER_SLOTS} margin={PHONE_MARGIN_PX} className={styles.slot}>
                <FeedCard
                  item={item}
                  now={now}
                  query={searching ? q : ""}
                  state={states[item.id] ?? "idle"}
                  away={away}
                  progress={progress}
                  onCopy={copy}
                  onDownload={downloadItem}
                />
              </LazySlot>
            ))}
            {shown.length > limit && <RevealMore remaining={shown.length - limit} onMore={more} />}
          </div>
          {none && (
            <div className={styles.empty}>
              <b>{none.title}</b>
              <p className={styles.soft}>Search looks at text, link addresses and file names.</p>
              {none.extra && <p className={styles.soft}>{none.extra}</p>}
              <Button
                size="touch"
                onClick={() => {
                  if (none.action === "Close search") setSearching(false);
                  setQ("");
                  setFilter("all");
                }}
              >
                {none.action}
              </Button>
            </div>
          )}
        </Body>
      </Screen>
      {sheetEl}
    </>
  );
}
