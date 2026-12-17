import { createRoot } from "react-dom/client";
import "./styles.css";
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

const files = {
  progress: fixtureProgress,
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

const fluid = ["peek", "pick", "drop"].includes(mode);
if (fluid) {
  let watching = false;
  const sync = () => {
    const shell = document.querySelector<HTMLElement>(".shell");
    const shade = document.querySelector<HTMLElement>(".shade");
    if (!shell || !shade) return;
    shade.style.height = `${shell.offsetHeight}px`;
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
