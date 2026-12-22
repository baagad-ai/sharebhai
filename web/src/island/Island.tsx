// The Island: one glass shape that grows and shrinks. State lives here (see
// state.ts); the views are in views.tsx. Rust owns the window and tells this
// page about the hotkey and the pointer through window.__island.
import { useCallback, useEffect, useLayoutEffect, useMemo, useReducer, useRef, useState, type ComponentProps } from "react";
import { choosePick, post } from "../pc/api";
import { useLiveState } from "../pc/useLiveState";
import { updateSettings } from "../pc/api";
import { AddPhone, Setup } from "./Setup";
import { preloadImages, TOUR_IMAGES } from "./preload";
import { Tour } from "./Tour";
import { fitsWindow, shouldRunSetup } from "./setupRules";
import { retryItem, webLeave, webReady } from "./api";
import { hostedAction, hostedLeaving, inIsland, type HostedSurface } from "./hosted";
import { PEEK_MS, peekHeld } from "./peekText";
import { useReaction } from "./useReaction";
import { isPublicBlocked } from "./publicBlock";
import { DropView, FilesProvider, PeekView, Panel, PickView, QuickLook, Rest, Strip, type History } from "./views";
import { useAllProgress } from "./common";
import type { Transfer } from "../shared/size";
import type { CapsuleProps } from "./Capsule";
import { capsuleShape } from "./capsuleView";
import type { PairedDevice, PendingRequest } from "../pc/types";
import type { FeedItem } from "../shared/feed";
import {
  activeTransfers,
  detectArrival,
  initialState,
  reduce,
  skipNoticeLeft,
  type Seen,
} from "./state";

const HOVER_OPEN_MS = 160;
const HOVER_CLOSE_MS = 450;
const MORPH_MS = 520;

declare global {
  interface Window {
    __islandDebug?: boolean;
  }
}

/** Debug only (window.__islandDebug): says so when the content spills out of the shape or the window. */
function checkOverflow(el: HTMLElement) {
  if (!window.__islandDebug) return;
  const r = el.getBoundingClientRect();
  const bad: string[] = [];
  if (el.scrollHeight > el.clientHeight + 1) bad.push(`scrollHeight ${el.scrollHeight} > ${el.clientHeight}`);
  if (r.bottom > window.innerHeight) bad.push(`bottom ${Math.round(r.bottom)} > window ${window.innerHeight}`);
  el.querySelectorAll<HTMLElement>("button, a, h2, summary, input").forEach((n) => {
    const b = n.getBoundingClientRect();
    if (b.width && (b.bottom > r.bottom + 0.5 || b.top < r.top - 0.5 || b.right > r.right + 0.5 || b.left < r.left - 0.5)) {
      bad.push(`${n.tagName} "${(n.textContent ?? "").slice(0, 24)}" outside the shape`);
    }
  });
  if (bad.length) console.warn("island overflow:", el.className, bad.join("; "));
}

const SPRING =
  typeof CSS !== "undefined" && CSS.supports("transition-timing-function", "linear(0, 1)")
    ? "linear(0, 0.034 2%, 0.13 4.2%, 0.475 10.2%, 0.735 15.4%, 0.886 20.5%, 0.979 26.5%, 1.019 32.6%, 1.028 37.3%, 1.024 43.4%, 1.005 56%, 0.999 69%, 1)"
    : "cubic-bezier(0.32, 0.72, 0, 1)";

type Box = { w: number; h: number; r: number };

const isFluid = (el: HTMLElement) => ["s-setup", "s-peek", "s-pick", "s-drop", "s-rest"].some((c) => el.classList.contains(c));

/**
 * The morph. The shell takes a box that holds both the old and the new shape
 * and a clip-path animates from one to the other, so nothing is laid out or
 * repainted per frame. The shadow is its own layer and only scales. After
 * every shape change the final box is reported to Rust for click-through.
 */
function useMorph(mode: string, hosted: boolean) {
  const shell = useRef<HTMLDivElement>(null);
  const shade = useRef<HTMLDivElement>(null);
  const last = useRef<Box | null>(null);
  const posted = useRef("");

  const report = useCallback(() => {
    const el = shell.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    // In the drop tray the PC matches a drop to a target by position, so it needs each target's box.
    const targets = [...el.querySelectorAll<HTMLElement>("[data-target]")].map((t) => {
      const b = t.getBoundingClientRect();
      return { id: t.dataset.target ?? "", x: b.x, y: b.y, w: b.width, h: b.height };
    });
    const shape = { x: r.x, y: r.y, w: r.width, h: r.height, mode: el.dataset.mode ?? "rest", targets };
    const key = JSON.stringify(shape);
    if (key === posted.current) return;
    posted.current = key;
    void post(hosted ? "/pc/api/island/shape?host=web" : "/pc/api/island/shape", shape);
  }, [hosted]);

  useLayoutEffect(() => {
    const el = shell.current;
    const sh = shade.current;
    if (!el || !sh) return;
    el.getAnimations().forEach((a) => a.cancel());
    sh.getAnimations().forEach((a) => a.cancel());
    el.style.width = "";
    el.style.height = "";
    el.classList.remove("morphing", "compact", "compact2");
    const fits = () => fitsWindow(el.offsetHeight, window.innerHeight);
    if (el.classList.contains("s-setup") && !fits()) {
      el.classList.add("compact");
      if (!fits()) el.classList.add("compact2");
    }
    const now: Box = {
      w: el.offsetWidth,
      h: el.offsetHeight,
      r: parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0,
    };
    sh.style.height = isFluid(el) ? `${now.h}px` : "";
    sh.style.width = el.classList.contains("s-rest") ? `${now.w}px` : "";
    const prev = last.current;
    last.current = now;
    report();
    checkOverflow(el);
    if (
      !prev ||
      (prev.w === now.w && prev.h === now.h) ||
      matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      return;
    }
    const W = Math.max(prev.w, now.w);
    const H = Math.max(prev.h, now.h);
    const inset = (b: Box) =>
      `inset(0px ${(W - b.w) / 2}px ${H - b.h}px ${(W - b.w) / 2}px round ${b.r}px)`;
    el.style.width = `${W}px`;
    el.style.height = `${H}px`;
    el.classList.add("morphing");
    const a = el.animate([{ clipPath: inset(prev) }, { clipPath: inset(now) }], {
      duration: MORPH_MS,
      easing: SPRING,
      fill: "forwards",
    });
    a.onfinish = () => {
      el.style.width = "";
      el.style.height = "";
      el.classList.remove("morphing");
      a.cancel();
    };
    sh.animate(
      [
        { transform: `translateX(-50%) scale(${prev.w / now.w}, ${prev.h / now.h})` },
        { transform: "translateX(-50%) scale(1, 1)" },
      ],
      { duration: MORPH_MS, easing: SPRING },
    );
  }, [mode, report]);

  // A setup step is as tall as its content. When the content changes without a
  // new step (a disclosure opens), the shadow and the reported shape follow.
  useEffect(() => {
    const el = shell.current;
    const sh = shade.current;
    if (!el || !sh) return;
    const ro = new ResizeObserver(() => {
      if (el.classList.contains("morphing") || !isFluid(el)) return;
      sh.style.height = `${el.offsetHeight}px`;
      sh.style.width = el.classList.contains("s-rest") ? `${el.offsetWidth}px` : "";
      report();
      checkOverflow(el);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [report]);

  // The window can change size (another monitor): the shape moves with it.
  useEffect(() => {
    window.addEventListener("resize", report);
    return () => window.removeEventListener("resize", report);
  }, [report]);

  return { shell, shade, report };
}

function RestLive({ transfers, ...rest }: Omit<CapsuleProps, "moving"> & { transfers: Transfer[] }) {
  const live = useAllProgress();
  const moving = useMemo(() => activeTransfers(transfers, live), [transfers, live]);
  return <Rest {...rest} moving={moving} />;
}

function PeekLive({ transfers, ...rest }: Omit<ComponentProps<typeof PeekView>, "sending"> & { transfers: Transfer[] }) {
  const live = useAllProgress();
  const sending = useMemo(() => activeTransfers(transfers, live).find((t) => t.state === "sending"), [transfers, live]);
  return <PeekView {...rest} sending={sending} />;
}

const NO_TRANSFERS: Transfer[] = [];
const NO_FEED: FeedItem[] = [];
const NO_PENDING: PendingRequest[] = [];
const NO_DEVICES: PairedDevice[] = [];
const NO_BOARDS: History["boards"] = [];
const NO_COUNTS: History["counts"] = { total: 0, unpinned: 0, pinned: 0, shelf: 0 };

export function Island({ hosted = null }: { hosted?: HostedSurface | null }) {
  const { state: pc, live, progress } = useLiveState();
  const [s, dispatch] = useReducer(reduce, hosted, (h) => (h ? reduce(initialState, hostedAction(h)) : initialState));
  // The file shown large, if any. The Quick look lives inside the panel so it stays inside the visible shape.
  const [lookId, setLookId] = useState<number | null>(hosted?.kind === "look" ? hosted.itemId : null);
  // The setup card changes size from step to step, so each step is its own shape.
  const [setupStep, setSetupStep] = useState("welcome");
  // The tour lives in the setup shape: offered once after Done, replayed from the tray.
  const [tour, setTour] = useState<null | "offer" | "replay">(hosted?.kind === "tour" ? "replay" : null);
  const tourRef = useRef(tour);
  tourRef.current = tour;
  const [restShape, setRestShape] = useState("");
  const shapeKey = s.mode === "setup" ? `setup:${setupStep}` : s.mode === "rest" ? `rest:${restShape}` : s.mode;
  const kClass = s.mode === "setup" ? ` k-${setupStep}` : "";
  const { shell, shade, report } = useMorph(shapeKey, hosted !== null);
  const [hot, setHot] = useState<string | null>(null);
  const [dragged, setDragged] = useState<{ name: string; more: number } | null>(null);
  // "Add a phone" from the capsule, the strip or the tray: open the panel on it.
  const [addPhone, setAddPhone] = useState(hosted?.kind === "addPhone");
  const [setupDismissed, setSetupDismissed] = useState(false);
  const setupStarted = useRef(false);
  const deviceCount = pc?.devices.length ?? 0;
  const reaction = useReaction({
    loaded: !!pc,
    devices: pc?.devices ?? [],
    outcome: pc?.sendOutcome ?? { id: 0, kind: "none", text: "", itemId: null },
    lastWinkAt: pc?.lastWinkAt ?? 0,
    onWink: (at) => void updateSettings({ lastWinkAt: at }),
  });
  useEffect(() => {
    if (s.mode === "setup") preloadImages(TOUR_IMAGES);
  }, [s.mode]);
  const seen = useRef<Seen | null>(null);
  const enter = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const leave = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const lookRef = useRef<number | null>(null);
  lookRef.current = lookId;
  const holds = useRef({ hover: false, focus: false });
  useEffect(() => {
    holds.current.focus = false;
  }, [s.peek]);
  const onPeekHold = useCallback((held: boolean) => {
    holds.current.focus = held;
    dispatch({ t: "hold", held: peekHeld(holds.current) });
  }, []);
  const modeRef = useRef(s.mode);
  modeRef.current = s.mode;

  const pcFeed = pc?.feed;
  const pcPending = pc?.pending;
  const feed = useMemo(() => pcFeed ?? NO_FEED, [pcFeed]);
  const pending = useMemo(() => pcPending ?? NO_PENDING, [pcPending]);
  const boards = pc?.boards ?? NO_BOARDS;
  const counts = pc?.historyCounts ?? NO_COUNTS;
  const rev = pc?.historyRev ?? 0;
  const retentionDays = pc?.retentionDays ?? 30;
  const retentionCount = pc?.retentionCount ?? 2000;
  const history: History = useMemo(
    () => ({ feed, boards, counts, rev, retentionDays, retentionCount }),
    [feed, boards, counts, rev, retentionDays, retentionCount],
  );

  // A copy marked private was skipped: say so quietly for a few seconds.
  const [skipped, setSkipped] = useState(false);
  const skippedAt = pc?.privateSkippedAt ?? 0;
  useEffect(() => {
    const left = skipNoticeLeft(skippedAt, Date.now());
    if (left <= 0) return;
    setSkipped(true);
    const t = setTimeout(() => setSkipped(false), left);
    return () => clearTimeout(t);
  }, [skippedAt]);

  // Arrivals: a new item from a phone, or a pairing request, peeks out.
  useEffect(() => {
    if (!pc || hosted) return;
    const r = detectArrival(seen.current, feed, pending, pc.notice);
    seen.current = r.seen;
    if (r.peek) dispatch({ t: "peek", peek: r.peek });
  }, [pc, feed, pending, hosted]);

  // The tray's targets can change while it is open (a phone pairs): tell the PC where they are.
  useEffect(() => {
    if (s.mode === "drop") report();
  }, [s.mode, deviceCount, report]);

  // Files from Explorer's Send to: the picker opens when they arrive and closes when they are sent or cancelled.
  const picking = !!pc?.pick;
  useEffect(() => {
    if (!hosted) dispatch({ t: picking ? "pick-open" : "pick-close" });
  }, [picking, hosted]);

  // A pairing peek ends when its request is answered or expires.
  useEffect(() => {
    if (s.peek?.kind === "pair") {
      const id = s.peek.requestId;
      if (!pending.some((p) => p.id === id)) dispatch({ t: "dismiss" });
    }
  }, [s.peek, pending]);

  // An item peek closes by itself unless the pointer is on it.
  useEffect(() => {
    if (s.mode !== "peek" || s.peek?.kind === "pair" || s.held) return;
    const t = setTimeout(() => dispatch({ t: "peek-timeout" }), PEEK_MS);
    return () => clearTimeout(t);
  }, [s.mode, s.peek, s.held]);

  // Esc steps back; the hotkey and the pointer arrive from Rust.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      // Esc leaves the setup the same way Skip does.
      if (modeRef.current === "setup") {
        if (tourRef.current) closeTour();
        else finishSetup();
        return;
      }
      if (modeRef.current === "pick") {
        void choosePick(null);
        return;
      }
      // Esc closes the Quick look first, then steps back as before.
      if (lookRef.current !== null) setLookId(null);
      else dispatch({ t: "escape" });
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  const finishSetup = useCallback(() => {
    void updateSettings({ setupDone: true });
    setSetupDismissed(true);
    dispatch({ t: "setup-close" });
  }, []);

  const doneSetup = useCallback(() => {
    void updateSettings({ setupDone: true });
    setSetupDismissed(true);
    setTour("offer");
  }, []);

  const closeTour = useCallback(() => {
    setTour(null);
    dispatch({ t: "setup-close" });
  }, []);

  const replayTour = useCallback(() => {
    setTour("replay");
    dispatch({ t: "setup-open" });
  }, []);

  // The first run opens the setup by itself, once per launch.
  useEffect(() => {
    if (hosted || setupStarted.current || !shouldRunSetup(pc, setupDismissed)) return;
    setupStarted.current = true;
    dispatch({ t: "setup-open" });
  }, [pc, setupDismissed, hosted]);


  const openPanel = useCallback(() => dispatch({ t: "open-panel" }), []);
  const closePanel = useCallback(() => dispatch({ t: "escape" }), []);

  const openAddPhone = useCallback(() => {
    setAddPhone(true);
    dispatch({ t: "open-panel" });
  }, []);

  const applySurface = useCallback((surface: HostedSurface) => {
    const plan = inIsland(surface);
    setLookId(plan.lookId);
    setAddPhone(plan.addPhone);
    setTour(plan.tour);
    dispatch(plan.action);
  }, []);

  const onEnter = useCallback(() => {
    clearTimeout(leave.current);
    clearTimeout(enter.current);
    const m = modeRef.current;
    if (m === "peek") {
      holds.current.hover = true;
      dispatch({ t: "hold", held: true });
    } else if (m === "rest") enter.current = setTimeout(() => dispatch({ t: "hover-open" }), HOVER_OPEN_MS);
  }, []);

  const onLeave = useCallback(() => {
    clearTimeout(enter.current);
    clearTimeout(leave.current);
    const m = modeRef.current;
    if (m === "peek") {
      holds.current.hover = false;
      dispatch({ t: "hold", held: peekHeld(holds.current) });
      return;
    }
    if (m !== "strip") return;
    leave.current = setTimeout(() => {
      // Someone is typing: stay open.
      const a = document.activeElement;
      if (a instanceof HTMLInputElement && a.value) return;
      dispatch({ t: "hover-close" });
    }, HOVER_CLOSE_MS);
  }, []);

  useEffect(() => {
    const api = {
      toggle: () => dispatch({ t: "toggle" }),
      open: applySurface,
      back: (to: "strip" | "rest") => dispatch(to === "strip" ? { t: "hover-open" } : { t: "escape" }),
      addPhone: openAddPhone,
      tour: replayTour,
      enter: onEnter,
      leave: onLeave,
      // The PC tells the page how a file drag is going: enter, over (with the hot target), leave.
      drag: (kind: string, arg: string | { name: string; more: number } | null) => {
        if (kind === "enter") {
          setDragged(arg !== null && typeof arg === "object" ? arg : null);
          dispatch({ t: "drag-enter" });
        } else if (kind === "over") setHot(typeof arg === "string" ? arg : null);
        else if (kind === "leave") {
          setHot(null);
          dispatch({ t: "drag-leave" });
        }
      },
    };
    (window as unknown as { __island: typeof api }).__island = api;
  }, [onEnter, onLeave, openAddPhone, replayTour, applySurface]);

  useEffect(
    () => () => {
      clearTimeout(enter.current);
      clearTimeout(leave.current);
    },
    [],
  );

  const transfers = pc?.transfers ?? NO_TRANSFERS;
  const look = useCallback(
    (id: number) => {
      setLookId(id);
      dispatch({ t: "open-panel" });
    },
    [],
  );
  const devices = pc?.devices ?? NO_DEVICES;
  const clips = pc?.clips;
  const receiveDir = pc?.receiveDir;
  const showBhai = pc?.showBhai;
  const bhaiEnergy = pc?.bhaiEnergy;
  const files = useMemo(
    () => ({ progress, devices, clips, receiveDir, showBhai, energy: bhaiEnergy, look }),
    [progress, devices, clips, receiveDir, showBhai, bhaiEnergy, look],
  );
  // Leaving the panel closes the Quick look.
  useEffect(() => {
    if (s.mode !== "panel") {
      setLookId(null);
      setAddPhone(false);
    }
  }, [s.mode]);
  const lookItem = lookId === null ? undefined : feed.find((i) => i.id === lookId && i.file);

  useEffect(() => {
    if (hostedLeaving(hosted, s.mode)) void webLeave(s.mode as "strip" | "rest");
  }, [hosted, s.mode]);

  const readySent = useRef(false);
  useEffect(() => {
    if (!hosted || !pc || readySent.current) return;
    readySent.current = true;
    requestAnimationFrame(() => requestAnimationFrame(() => void webReady()));
  }, [hosted, pc]);

  const peekItem =
    s.peek?.kind === "item" ? feed.find((i) => i.id === (s.peek as { itemId: number }).itemId) : undefined;

  if (hostedLeaving(hosted, s.mode)) return null;

  return (
    <FilesProvider value={files}>
      <div className={`shade s-${s.mode}${kClass}`} ref={shade} aria-hidden />
      <div
        className={`shell s-${s.mode}${kClass}`}
        ref={shell}
        data-mode={s.mode}
        onMouseEnter={onEnter}
        onMouseLeave={onLeave}
        role="region"
        aria-label="sharebhai"
      >
        <div className="in" data-stage key={s.mode}>
          {s.mode === "rest" && <RestLive
              feed={feed}
              devices={devices}
              live={live}
              loaded={!!pc}
              notice={skipped ? "Skipped a private copy" : undefined}
              transfers={transfers}
              showBhai={pc?.showBhai}
              energy={pc?.bhaiEnergy}
              lastWinkAt={pc?.lastWinkAt}
              sharingOn={pc ? pc.lanEnabled && pc.lan.open : true}
              publicBlocked={isPublicBlocked(pc)}
              outcome={pc?.sendOutcome}
              pending={pending}
              reaction={reaction}
              onRetry={retryItem}
              onView={(v) => setRestShape(capsuleShape(v))}
            />}
          {s.mode === "peek" && (
            <PeekLive
              peek={s.peek}
              item={peekItem}
              request={pending.find((p) => s.peek?.kind === "pair" && p.id === s.peek.requestId)}
              toClipboard={pc?.phoneClipboardToPc ?? false}
              receiveDir={pc?.receiveDir}
              transfers={transfers}
              showBhai={pc?.showBhai}
              energy={pc?.bhaiEnergy}
              onHold={onPeekHold}
            />
          )}
          {s.mode === "drop" && (
            <DropView devices={devices} hot={hot} files={dragged} showBhai={pc?.showBhai} energy={pc?.bhaiEnergy} />
          )}
          {s.mode === "pick" && pc?.pick && (
            <PickView
              pick={pc.pick}
              devices={pc.devices}
              onChoose={(id) => {
                if (id !== "add") return choosePick(id);
                openAddPhone();
                return choosePick(null);
              }}
              onCancel={() => void choosePick(null)}
              showBhai={pc?.showBhai}
              energy={pc?.bhaiEnergy}
            />
          )}
          {s.mode === "strip" && (
            <Strip
              history={history}
              devices={devices}
              pending={pending}
              onOpenPanel={openPanel}
              onAddPhone={openAddPhone}
              publicBlocked={isPublicBlocked(pc)}
            />
          )}
          {s.mode === "panel" && (
            <Panel
              pc={pc ?? undefined}
              history={history}
              devices={devices}
              pending={pending}
              onClose={closePanel}
              startAtAddPhone={addPhone}
              addPhoneView={pc ? <AddPhone pc={pc} onDone={() => setAddPhone(false)} /> : undefined}
            />
          )}
          {s.mode === "setup" && pc && !tour && (
            <Setup pc={pc} onFinish={finishSetup} onDone={doneSetup} onStep={setSetupStep} />
          )}
          {s.mode === "setup" && tour && <Tour offer={tour === "offer"} onClose={closeTour} onStep={setSetupStep} />}
          {s.mode === "panel" && lookItem && <QuickLook item={lookItem} onClose={() => setLookId(null)} />}
        </div>
      </div>
    </FilesProvider>
  );
}
