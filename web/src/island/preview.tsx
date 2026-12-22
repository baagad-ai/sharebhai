import { createRoot } from "react-dom/client";
import "./styles.css";
import { staticProgress } from "../pc/progressStore";
import { fixtureDevices, fixtureHistory, fixtureLook, fixtureProgress, fixtureThumbs } from "./fixtures";
import { P2_STATES } from "./p2States";
import { P3_STATES, installPreviewApi } from "./p3States";
import { P4_STATES, installP4Api } from "./p4States";
import { DropView, FilesProvider, Panel, PickView, QuickLook, Strip } from "./views";

type View = "strip" | "panel" | "drop" | "pick" | "look" | "p2" | "p3" | "p4";
const params = new URLSearchParams(location.search);
const view = (params.get("view") ?? "strip") as View;
const p2 = view === "p2" ? P2_STATES.find((s) => s.id === params.get("state")) : undefined;
const p3 = view === "p3" ? P3_STATES.find((s) => s.id === params.get("state")) : undefined;
const p4 = view === "p4" ? P4_STATES.find((s) => s.id === params.get("state")) : undefined;
if (view === "p3") installPreviewApi();
if (view === "p4") installP4Api();
const mode = p4 ? "panel" : p3 ? p3.mode : p2 ? p2.mode : view === "look" ? "panel" : view;

interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

const CONTROL_KINDS: [string, string][] = [
  ["button", "button"],
  ["[role='option']", "option"],
  ["[data-ui='chip']", "chip"],
  ["[data-ui='bhai']", "bhai"],
  ["[role='progressbar']", "progress"],
  ["img", "image"],
  ["svg", "icon"],
];

function collectBoxes(originX: number, originY: number) {
  const shell = document.querySelector<HTMLElement>(".shell")!;
  const rel = (r: { left: number; top: number; width: number; height: number }): Box => ({
    x: r.left - originX,
    y: r.top - originY,
    w: r.width,
    h: r.height,
  });
  const visible = (el: Element) => {
    const style = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return style.visibility !== "hidden" && style.display !== "none" && r.width > 1 && r.height > 1;
  };
  const meets = (a: DOMRect, b: DOMRect) =>
    Math.min(a.right, b.right) - Math.max(a.left, b.left) > 0.5 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 0.5;
  const clipsOf = (el: Element) => {
    const out: DOMRect[] = [];
    for (let n: Element | null = el; n && n !== document.body; n = n.parentElement) {
      const o = getComputedStyle(n);
      if (n === shell || o.overflowX !== "visible" || o.overflowY !== "visible") out.push(n.getBoundingClientRect());
    }
    return out;
  };
  const text: (Box & { text: string })[] = [];
  const walker = document.createTreeWalker(shell, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const words = (node.nodeValue ?? "").trim();
    const parent = node.parentElement;
    if (!words || !parent || !visible(parent)) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    const clips = clipsOf(parent);
    for (const raw of range.getClientRects()) {
      if (raw.width < 0.5 || raw.height < 0.5 || !clips.every((c) => meets(raw, c))) continue;
      const left = Math.max(raw.left, ...clips.map((c) => c.left));
      const right = Math.min(raw.right, ...clips.map((c) => c.right));
      const top = Math.max(raw.top, ...clips.map((c) => c.top));
      const bottom = Math.min(raw.bottom, ...clips.map((c) => c.bottom));
      text.push({ text: words, ...rel({ left, top, width: right - left, height: bottom - top }) });
    }
  }
  const controls: (Box & { kind: string; name: string })[] = [];
  for (const [selector, kind] of CONTROL_KINDS) {
    for (const el of shell.querySelectorAll(selector)) {
      if (!visible(el)) continue;
      if (kind === "icon" && el.closest("button, [role='option'], [data-ui='chip'], [data-ui='bhai']")) continue;
      const name = el.getAttribute("aria-label") ?? (el.textContent ?? "").trim();
      controls.push({ kind, name, ...rel(el.getBoundingClientRect()) });
    }
  }
  const rect = shell.getBoundingClientRect();
  const radius = Math.min(parseFloat(getComputedStyle(shell).borderTopLeftRadius) || 0, rect.width / 2, rect.height / 2);
  return { shell: { ...rel(rect), radius }, text, controls };
}

Object.assign(window, { __islandBoxes: collectBoxes });

const files = {
  progress: staticProgress(fixtureProgress),
  devices: fixtureDevices,
  look: () => {},
  thumbFor: (id: number) => fixtureThumbs[id % fixtureThumbs.length],
};

function Body() {
  if (p4) return <>{p4.render()}</>;
  if (p3) return <>{p3.render()}</>;
  if (p2) return <>{p2.render()}</>;
  switch (view) {
    case "strip":
      return <Strip history={fixtureHistory} devices={fixtureDevices} pending={[]} onOpenPanel={() => {}} />;
    case "panel":
      return <Panel history={fixtureHistory} devices={fixtureDevices} pending={[]} onClose={() => {}} />;
    case "drop":
      return <DropView devices={fixtureDevices} hot="d1" />;
    case "pick":
      return (
        <PickView
          pick={{ count: 1, name: "holiday-photo.jpg", folders: 0 }}
          devices={fixtureDevices}
          onChoose={async () => ({ ok: true, response: new Response(null, { status: 204 }) })}
          onCancel={() => {}}
        />
      );
    case "look":
      return (
        <>
          <Panel history={fixtureHistory} devices={fixtureDevices} pending={[]} onClose={() => {}} />
          <QuickLook item={fixtureLook} onClose={() => {}} />
        </>
      );
    case "p2":
    case "p3":
    case "p4":
      return null;
  }
}

const fluid = ["rest", "peek", "pick", "drop"].includes(mode);
if (fluid) {
  let watching = false;
  const sync = () => {
    const shell = document.querySelector<HTMLElement>(".shell");
    const shade = document.querySelector<HTMLElement>(".shade");
    if (!shell || !shade) return;
    shade.style.height = `${shell.offsetHeight}px`;
    if (mode === "rest") shade.style.width = `${shell.getBoundingClientRect().width}px`;
    if (!watching) {
      watching = true;
      new ResizeObserver(sync).observe(shell);
    }
  };
  new MutationObserver(sync).observe(document.body, { childList: true, subtree: true });
}

createRoot(document.getElementById("root")!).render(
  <FilesProvider value={files}>
    <div className={`shade s-${mode}`} aria-hidden />
    <div className={`shell s-${mode}`} data-mode={mode} role="region" aria-label="sharebhai">
      <div className="in" data-stage>
        <Body />
      </div>
    </div>
  </FilesProvider>,
);

if (p2?.after) {
  const copy = p2.after;
  const ok = copy === "copy-ok";
  Object.defineProperty(navigator, "clipboard", { value: { writeText: () => (ok ? Promise.resolve() : Promise.reject(new Error("blocked"))) }, configurable: true });
  document.execCommand = () => ok;
  const press = () => {
    const copyButton = [...document.querySelectorAll("button")].find((b) => b.textContent === "Copy");
    if (copyButton) copyButton.click();
    else requestAnimationFrame(press);
  };
  requestAnimationFrame(press);
}
