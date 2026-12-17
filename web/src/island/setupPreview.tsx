import { createRoot } from "react-dom/client";
import { useMemo, useState } from "react";
import "./styles.css";
import { refreshPairing } from "../pc/api";
import type { PcState } from "../pc/types";
import { SaveFolder, Setup } from "./Setup";
import {
  ConnectedScreen,
  FirewallScreen,
  QrScreen,
  RequestScreen,
  TourCardScreen,
  TourOfferScreen,
  WelcomeScreen,
  type FirewallScreenProps,
} from "./SetupScreens";
import type { Fix } from "./setupRules";

const noop = () => {};
const panelWidth = Number(new URLSearchParams(location.search).get("panel") ?? 0);
const framed = panelWidth === 0;
const went = (what: string) => () => document.body.setAttribute("data-went", what);

function qrSample(): string {
  const cells: string[] = [];
  const n = 25;
  let seed = 7;
  const next = () => {
    seed = (seed * 1103515245 + 12345) % 2147483648;
    return seed / 2147483648;
  };
  const finder = (x: number, y: number) =>
    `<path fill-rule="evenodd" d="M${x} ${y}h7v7h-7zM${x + 1} ${y + 1}v5h5v-5zM${x + 2} ${y + 2}h3v3h-3z"/>`;
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      if ((x < 8 && y < 8) || (x > n - 9 && y < 8) || (x < 8 && y > n - 9)) continue;
      if (next() > 0.5) cells.push(`<rect x="${x}" y="${y}" width="1" height="1"/>`);
    }
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${n} ${n}">${finder(0, 0)}${finder(n - 7, 0)}${finder(0, n - 7)}${cells.join("")}</svg>`;
  return URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
}

function Firewall({ view, checked = false, declined = false }: { view: FirewallScreenProps["view"]; checked?: boolean; declined?: boolean }) {
  const [check, setCheck] = useState({ busy: false, checked, failed: false });
  const [fix, setFix] = useState<Fix>({ busy: false, result: declined ? "declined" : null });
  const [shown, setShown] = useState(view);
  const onCheckAgain = () => {
    setCheck({ busy: true, checked: false, failed: false });
    setTimeout(() => setCheck({ busy: false, checked: true, failed: false }), 700);
  };
  return (
    <FirewallScreen
      view={shown}
      error={view === "failed" ? "No address" : null}
      check={check}
      actionError=""
      onContinue={() => setShown("waiting")}
      onSkipStep={noop}
      onContinueAnyway={went("qr")}
      onOpenFirewall={noop}
      onAllowFirewall={() => setFix({ busy: true, result: null })}
      onMakePrivate={() => setFix({ busy: true, result: null })}
      fix={fix}
      onCheckAgain={onCheckAgain}
      onAllowPublic={went("public-anyway")}
      onPhoneConnects={noop}
      onSkipSetup={went("skip")}
      framed={framed}
    />
  );
}

function Row({ row }: { row: string }) {
  const src = useMemo(qrSample, []);
  switch (row) {
    case "s0":
      return <Firewall view="checking" />;
    case "s2d":
      return <Firewall view="explain" declined />;
    case "s6d":
      return <Firewall view="blocked" declined />;
    case "s7d":
      return <Firewall view="public" declined />;
    case "s1":
      return <WelcomeScreen folder={<SaveFolder dir="C:\Users\Priya\Downloads\sharebhai" />} onStart={noop} onSkipSetup={went("skip")} />;
    case "s2":
      return <Firewall view="explain" />;
    case "s3":
      return <Firewall view="failed" />;
    case "s4":
      return <Firewall view="waiting" />;
    case "s5":
      return <Firewall view="allowed" />;
    case "s6":
      return <Firewall view="blocked" />;
    case "s7":
      return <Firewall view="public" />;
    case "s8":
      return (
        <QrScreen
          src={src}
          address="192.168.1.24:8787"
          expired={false}
          copied={false}
          error=""
          onCopy={noop}
          onNewCode={noop}
          onSkipStep={noop}
          onSkipSetup={went("skip")}
          framed={framed}
        />
      );
    case "s9":
      return (
        <QrScreen
          src={src}
          address="192.168.1.24:8787"
          expired
          copied={false}
          error=""
          onCopy={noop}
          onNewCode={() => void refreshPairing()}
          onSkipStep={noop}
          onSkipSetup={went("skip")}
        />
      );
    case "s10":
      return (
        <RequestScreen
          request={{ id: "r1", deviceName: "Pixel 8", code: "4719" }}
          error=""
          busy={null}
          onAllow={noop}
          onDeny={noop}
          onSkipSetup={went("skip")}
        />
      );
    case "s11":
      return <ConnectedScreen name="Pixel 8" fingerprint="7F3A91C20B5E44D8" onDone={noop} />;
    case "s12":
      return <TourOfferScreen onTake={noop} onNotNow={noop} />;
    default:
      return <TourCardScreen index={(Number(row.slice(1)) - 12) as 1 | 2 | 3 | 4} onNext={noop} onSkip={noop} />;
  }
}

const params = new URLSearchParams(location.search);
const pcBase = {
  setupDone: false,
  receiveDir: "C:\\Users\\Priya\\Downloads\\sharebhai",
  lan: { open: params.get("flow") === "open", bound: true, error: null, public: false, publicBlocked: false },
  lanUrl: "http://192.168.1.24:8787/",
  pairUrl: "http://192.168.1.24:8787/#t=abc",
  pairingExpiresAt: 0,
  devices: [],
  pending: [],
} as unknown as PcState;

function Flow() {
  const [pc, setPc] = useState<PcState>(pcBase);
  (window as unknown as { __setPc: (patch: Partial<PcState>) => void }).__setPc = (patch) => setPc((cur) => ({ ...cur, ...patch }));
  return <Setup pc={pc} onFinish={went("skip")} onDone={went("done")} />;
}

const row = params.get("row") ?? "s1";
createRoot(document.getElementById("root")!).render(
  panelWidth ? (
    <div className="shell s-panel" data-mode="panel">
      <div className="in">
        <div className="addphone" style={{ width: panelWidth }}>
          <Row row={row} />
        </div>
      </div>
    </div>
  ) : (
  <>
    <div className="shade s-setup" aria-hidden />
    <div className="shell s-setup" data-mode="setup">
      <div className="in">
        {params.get("flow") ? <Flow /> : <Row row={row} />}
      </div>
    </div>
  </>
  ),
);
