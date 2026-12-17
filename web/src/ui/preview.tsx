import { createRoot } from "react-dom/client";
import { useEffect, useRef, useState } from "react";
import "@fontsource/outfit/latin-400.css";
import "@fontsource/outfit/latin-500.css";
import "@fontsource/outfit/latin-600.css";
import "@fontsource/jetbrains-mono/latin-400.css";
import "@fontsource/jetbrains-mono/latin-600.css";
import "./preview.css";
import {
  BigCode,
  Button,
  BHAI_GLOW,
  BHAI_LABEL,
  BHAI_STATES,
  Bhai,
  Chip,
  Confirm,
  Field,
  FilterChips,
  Fingerprint,
  ICON_NAMES,
  Icon,
  IconButton,
  LinkButton,
  Mark,
  Menu,
  Notice,
  Progress,
  Segmented,
  Sheet,
  Steps,
  Switch,
  Tabs,
  TargetList,
  Wordmark,
  type ButtonVariant,
  type IconName,
  type Target,
} from "./index";

const ico = (name: IconName, size: 16 | 20 | 24 = 20) => <Icon name={name} size={size} />;

const noop = () => {};

const KINDS: { kind: ButtonVariant; label: string; text: string }[] = [
  { kind: "primary", label: "Primary", text: "Send" },
  { kind: "glass", label: "Glass", text: "Copy" },
  { kind: "quiet", label: "Quiet", text: "Not now" },
  { kind: "danger", label: "Danger", text: "Remove" },
];

const iconFor = (kind: ButtonVariant) => (kind === "primary" ? ico("send", 16) : kind === "glass" ? ico("copy", 16) : undefined);

function ButtonMatrix() {
  return (
    <div className="pv-grid" data-section="buttons">
      <span />
      {["Default", "Hover", "Keyboard focus", "Disabled"].map((c) => (
        <span key={c} className="pv-cap">
          {c}
        </span>
      ))}
      {KINDS.map(({ kind, label, text }) => (
        <div key={kind} style={{ display: "contents" }}>
          <span className="pv-soft">{label}</span>
          <Button variant={kind} icon={iconFor(kind)}>
            {text}
          </Button>
          <Button variant={kind} icon={iconFor(kind)} data-force="hover">
            {text}
          </Button>
          <Button variant={kind} icon={iconFor(kind)} data-force="focus">
            {text}
          </Button>
          <Button variant={kind} icon={iconFor(kind)} disabled>
            {text}
          </Button>
        </div>
      ))}
    </div>
  );
}

function Sizes() {
  return (
    <div className="pv-row" data-section="sizes">
      <Button size="compact">Compact 28</Button>
      <Button>PC 32</Button>
      <Button size="large">Large 40</Button>
      <Button size="touch" variant="primary">
        Phone 44
      </Button>
      <Button variant="danger-solid" size="compact">
        Remove
      </Button>
      <Button variant="done">Copied</Button>
      <Button busy>Sending</Button>
      <IconButton label="More" kind="glass">
        {ico("more")}
      </IconButton>
      <IconButton label="More compact" size="compact">
        {ico("more")}
      </IconButton>
      <IconButton label="More touch" size="touch" kind="glass">
        {ico("more")}
      </IconButton>
      <LinkButton>Add another phone</LinkButton>
    </div>
  );
}

function Filters() {
  const [value, setValue] = useState("all");
  const [tab, setTab] = useState("recent");
  return (
    <div className="pv-stack" data-section="chips">
      <div className="pv-row">
        <Chip tone="live" dot>
          2 phones here
        </Chip>
        <Chip tone="ok" dot>
          Here now
        </Chip>
        <Chip tone="ok">Sent</Chip>
        <Chip tone="warn" dot>
          Pinned
        </Chip>
        <Chip tone="warn">Plain HTTP</Chip>
        <Chip tone="bad">Couldn't send</Chip>
        <Chip tone="neutral">Waiting</Chip>
        <Chip tone="away">Away</Chip>
      </div>
      <FilterChips
        label="Filter history"
        value={value}
        onChange={setValue}
        options={[
          { id: "all", label: "All" },
          { id: "media", label: "Photos and videos" },
          { id: "files", label: "Files" },
          { id: "recent", label: "Recent" },
          { id: "pinned", label: "Pinned", count: 3 },
        ]}
      />
      <Tabs
        label="History"
        panelId="pv-tabpanel"
        value={tab}
        onChange={setTab}
        tabs={[
          { id: "recent", label: "Recent" },
          { id: "pinned", label: "Pinned", count: 3 },
        ]}
      />
      <div id="pv-tabpanel" role="tabpanel" aria-label="History panel" className="pv-cap">
        {tab === "recent" ? "Recent items" : "Pinned items"}
      </div>
    </div>
  );
}

function Notices() {
  return (
    <div className="pv-stack" data-section="notices">
      <Notice tone="warn" icon={ico("wifi")} title="Waits until iPhone opens sharebhai">
        It is not on this Wi-Fi right now.
      </Notice>
      <Notice
        tone="bad"
        icon={ico("alert")}
        title="Can't reach your PC"
        action={<Button size="compact">Try again</Button>}
      >
        Wake your PC or join its Wi-Fi. This page reconnects on its own.
      </Notice>
      <Notice tone="info" icon={ico("phone")} title="Pixel 8 is connected">
        Plain HTTP on your Wi-Fi.
      </Notice>
      <Notice tone="ok" icon={ico("check")} title="Allowed">
        Windows will let your phone reach this PC.
      </Notice>
    </div>
  );
}

function Fields() {
  return (
    <div className="pv-stack" data-section="fields">
      <Field label="Search" hideLabel pill leading={ico("search")} hotkey="/" placeholder="Search" />
      <Field label="Phone name" defaultValue="Pixel 8" size="lg" />
      <Field label="Name" defaultValue="" error="Type a name first, up to 64 characters." errorIcon={ico("alert", 16)} size="lg" />
      <Field label="Message" hideLabel placeholder="Type a message" size="touch" />
      <Field label="Disabled" defaultValue="Locked" disabled />
    </div>
  );
}

function Toggles() {
  const [a, setA] = useState(true);
  const [b, setB] = useState(false);
  const [mode, setMode] = useState("calm");
  return (
    <div className="pv-stack" data-section="toggles">
      <Switch label="Send PC copies to phones" help="Copies marked private, like passwords, are never sent." checked={a} onChange={setA} />
      <Switch label="Start with Windows" help="The island is ready when you sign in." checked={b} onChange={setB} showState />
      <Switch label="Show Bhai" checked busy onChange={noop} />
      <Switch label="Start with Windows (failed)" checked={false} onChange={noop} error="Windows did not accept the change." errorIcon={ico("alert", 16)} />
      <Segmented
        label="Bhai's energy"
        value={mode}
        onChange={setMode}
        options={[
          { value: "lively", label: "Lively" },
          { value: "calm", label: "Calm" },
          { value: "still", label: "Still" },
        ]}
      />
    </div>
  );
}

function Progression() {
  return (
    <div className="pv-stack" data-section="progress">
      <Steps current={2} total={3} caption="setup" />
      <Steps current={4} total={10} caption="tour" />
      <Progress value={62} label="12.4 MB, 62%" />
      <span className="pv-cap">12.4 MB · 62%</span>
    </div>
  );
}

function MenuDemo() {
  const opener = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const [last, setLast] = useState("none");
  const items = [
    { id: "show", label: "Show in folder", icon: ico("folder"), onSelect: () => setLast("show") },
    { id: "open", label: "Open", icon: ico("open"), shortcut: "Enter", onSelect: () => setLast("open") },
    { id: "send", label: "Send to…", icon: ico("send"), disabled: true, note: "Works once the file has finished.", onSelect: noop },
    { id: "pin", label: "Pin", icon: ico("pin"), onSelect: () => setLast("pin") },
    { id: "delete", label: "Delete", icon: ico("trash"), danger: true, separatorBefore: true, onSelect: () => setLast("delete") },
  ];
  return (
    <div className="pv-menu" data-section="menu">
      <div className="pv-stack">
        <span className="pv-cap">Open menu, still arriving</span>
        <Menu label="More static" items={items} onClose={noop} />
      </div>
      <div className="pv-stack">
        <span className="pv-cap">Submenu with heading and Back</span>
        <Menu
          label="Send to"
          heading="Send report.pdf to"
          items={[
            { id: "p", label: "Pixel 8", icon: ico("phone"), onSelect: noop },
            { id: "i", label: "iPhone", icon: ico("phone"), hint: "waits", onSelect: noop },
            { id: "all", label: "All phones", icon: ico("phones"), onSelect: noop },
          ]}
          backIcon={ico("back")}
          onBack={noop}
          onClose={noop}
        />
      </div>
      <div className="pv-stack">
        <Button ref={opener} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen((v) => !v)} id="menu-opener">
          Open menu
        </Button>
        <output id="menu-last" hidden>{last}</output>
        {open && <Menu label="More" items={items} onClose={() => setOpen(false)} opener={opener} />}
      </div>
    </div>
  );
}

const targets: Target[] = [
  { id: "all", title: "All phones", sub: "2 phones", icon: ico("phones") },
  { id: "pixel", title: "Pixel 8", sub: "Ready", icon: ico("phone") },
  { id: "iphone", title: "iPhone", sub: "Waits until it opens sharebhai", icon: ico("phone"), tone: "away" },
  { id: "shelf", title: "Keep on shelf", sub: "Choose later", icon: ico("shelf") },
];

function Targets() {
  const [hot, setHot] = useState<string | null>("pixel");
  const [chosen, setChosen] = useState("none");
  return (
    <div className="pv-stack" data-section="targets">
      <span className="pv-cap">Drop tray: passive, hot follows the pointer</span>
      <TargetList label="Drop to send" layout="row" mode="passive" targets={targets} hot={hot} onHot={setHot} />
      <span className="pv-cap">Picker: choose with the arrow keys</span>
      <TargetList label="Send to" layout="row" mode="choose" targets={targets} hot="pixel" onChoose={setChosen} onCancel={() => setChosen("cancel")} />
      <span className="pv-cap">Card menu: column</span>
      <TargetList label="Send report.pdf to" layout="column" mode="choose" targets={targets.slice(1)} onChoose={setChosen} onCancel={() => setChosen("cancel")} />
      <output id="target-last" hidden>{chosen}</output>
    </div>
  );
}

function SheetDemo() {
  const opener = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  return (
    <div className="pv-row" data-section="sheet">
      <Button id="sheet-opener" ref={opener} onClick={() => setOpen(true)}>
        Open sheet
      </Button>
      <Sheet open={open} label="Connection" onClose={() => setOpen(false)} opener={opener}>
        <div className="pv-stack">
          <strong>Connection</strong>
          <Button variant="primary" size="touch" wide>
            Secure this phone
          </Button>
          <Button size="touch" wide onClick={() => setOpen(false)}>
            Close
          </Button>
        </div>
      </Sheet>
    </div>
  );
}

function Codes() {
  return (
    <div className="pv-row" data-section="codes">
      <Fingerprint value="7F3A91C20B5E44D8" />
      <BigCode value="4719" label="Pairing code" />
    </div>
  );
}

const BHAI_SIZES = [18, 24, 36, 56, 72];
const MARK_SIZES = [16, 20, 24, 32, 40, 48, 64, 128];

function BhaiBoard() {
  return (
    <div className="pv-stack" data-section="bhai">
      <div className="pv-tiles">
        {BHAI_STATES.map((state) => (
          <div key={state} className="pv-tile" data-state={state}>
            <Bhai state={state} size={56} label={BHAI_LABEL[state]} />
            <b>{BHAI_LABEL[state]}</b>
            <span className="pv-cap">Glow: {BHAI_GLOW[state]}</span>
          </div>
        ))}
      </div>
      <div className="pv-row">
        {BHAI_SIZES.map((size) => (
          <div key={size} className="pv-tile pv-tile-slim">
            <Bhai state="rest" size={size} />
            <span className="pv-cap">{size}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

function IconBoard() {
  return (
    <div className="pv-icons" data-section="icons">
      {ICON_NAMES.map((name) => (
        <div key={name} className="pv-icon">
          <Icon name={name} size={20} />
          <span className="pv-cap">{name}</span>
        </div>
      ))}
    </div>
  );
}

function MarkBoard() {
  return (
    <div className="pv-stack" data-section="marks">
      <div className="pv-row pv-bottom">
        {MARK_SIZES.map((size) => (
          <div key={size} className="pv-tile pv-tile-slim">
            <Mark size={size} />
            <span className="pv-cap">{size}</span>
          </div>
        ))}
      </div>
      <div className="pv-row">
        <Wordmark height={32} label="sharebhai" />
        <Wordmark height={20} label="sharebhai" />
      </div>
    </div>
  );
}

function ConfirmBoard() {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    box.current?.querySelector("[data-safe]")?.setAttribute("data-force", "focus");
  }, []);
  return (
    <div ref={box} className="pv-confirm" data-section="confirm">
      <Confirm question="Remove iPhone?" detail="It will need to scan the code on this PC again to reconnect." safeLabel="Keep" riskyLabel="Remove" onSafe={noop} onRisky={noop} />
    </div>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section>
      <h2>{title}</h2>
      {children}
    </section>
  );
}

function Page() {
  return (
    <main className="pv">
      <header>
        <h1>Controls</h1>
        <p>Every control the app uses. Four button kinds, one primary per view, labels are verbs.</p>
      </header>
      <Section title="Buttons">
        <ButtonMatrix />
      </Section>
      <Section title="Sizes and other buttons">
        <Sizes />
      </Section>
      <Section title="Bhai, ten states and sizes">
        <BhaiBoard />
      </Section>
      <Section title="Icons, line 1.75 stroke at 20 px">
        <IconBoard />
      </Section>
      <Section title="Mark and wordmark">
        <MarkBoard />
      </Section>
      <div className="pv-cols">
        <Section title="Chips, filters and tabs">
          <Filters />
        </Section>
        <Section title="Feedback">
          <Notices />
        </Section>
        <Section title="Fields">
          <Fields />
        </Section>
        <Section title="Switches and segmented">
          <Toggles />
        </Section>
        <Section title="Progress and steps">
          <Progression />
        </Section>
        <Section title="Codes">
          <Codes />
        </Section>
        <Section title="Confirm">
          <ConfirmBoard />
        </Section>
      </div>
      <Section title="Menu">
        <MenuDemo />
      </Section>
      <Section title="Send to targets">
        <Targets />
      </Section>
      <Section title="Sheet">
        <SheetDemo />
      </Section>
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<Page />);
