import type { ReactNode, Ref } from "react";
import { BHAI_LABEL, BigCode, Bhai, Button, Fingerprint, Icon, LinkButton, Notice, Steps, type BhaiState, type StepsProps } from "../ui";
import { CapsuleLine, DemoPc, DemoPhone, Pulse } from "./Frames";
import { TOUR_DEMOS } from "./Demos";
import {
  BLOCKED_STEPS,
  blockedCheckLine,
  fixLine,
  PUBLIC_STEPS,
  publicCheckLine,
  setupStepOf,
  showsHandSteps,
  type FirewallView,
  type Fix,
} from "./setupRules";
import { TOUR_CARDS } from "./tourData";
import { AllowedApps, FirewallDialog, NetworkProfile, UacPrompt } from "./WinMocks";

interface Common {
  headingRef?: Ref<HTMLHeadingElement>;
  onSkipSetup?: () => void;
  framed?: boolean;
}

function Frame({
  steps,
  onSkipSetup,
  onEscape,
  art,
  glow = true,
  framed = true,
  children,
}: {
  steps?: StepsProps;
  onSkipSetup?: () => void;
  onEscape?: () => void;
  art: ReactNode;
  glow?: boolean;
  framed?: boolean;
  children: ReactNode;
}) {
  return (
    <div
      className="fr"
      data-framed={framed || undefined}
      role="group"
      aria-labelledby="setup-h"
      onKeyDown={(e) => {
        const leave = onEscape ?? onSkipSetup;
        if (!framed || !leave || e.key !== "Escape" || e.defaultPrevented) return;
        e.preventDefault();
        leave();
      }}
    >
      {framed && onSkipSetup && (
        <span className="fr-skip">
          <Button variant="quiet" size="compact" onClick={onSkipSetup}>
            {"Skip\u00a0setup\u00a0·\u00a0Esc"}
          </Button>
        </span>
      )}
      <div className="fr-col1">
        {framed && steps && <Steps {...steps} />}
        {children}
      </div>
      <div className="fr-col2" data-glow={glow || undefined}>
        {art}
      </div>
    </div>
  );
}

function Title({ headingRef, children }: { headingRef?: Ref<HTMLHeadingElement>; children: ReactNode }) {
  return (
    <h2 id="setup-h" ref={headingRef} tabIndex={-1} className="fr-title">
      {children}
    </h2>
  );
}

const Face = ({ state, size }: { state: BhaiState; size: number }) => <Bhai state={state} size={size} label={BHAI_LABEL[state]} />;

const Acts = ({ children }: { children: ReactNode }) => <div className="fr-acts">{children}</div>;

function stepsFor(key: string): StepsProps | undefined {
  const at = setupStepOf(key);
  return at ? { ...at, caption: "setup" } : undefined;
}

export function WelcomeScreen({ folder, onStart, ...c }: Common & { folder: ReactNode; onStart: () => void }) {
  return (
    <Frame
      {...c}
      steps={stepsFor("welcome")}
      art={
        <div className="fr-stack">
          <CapsuleLine state="rest" line="Link from Pixel 8" em="now" />
          <div className="fr-row fr-row-end">
            <DemoPc>
              <CapsuleLine state="rest" line="Link from Pixel 8" size={22} />
            </DemoPc>
            <DemoPhone size="tall">
              <Bhai state="happy" size={40} />
            </DemoPhone>
          </div>
        </div>
      }
    >
      <Title headingRef={c.headingRef}>Welcome to sharebhai</Title>
      <p className="fr-lead">Send text, links and files between this PC and your phone.</p>
      <p className="fr-lead">It all stays on your Wi-Fi: no account, no cloud.</p>
      {folder}
      <Acts>
        <Button variant="primary" size="large" onClick={onStart}>
          Get started
        </Button>
      </Acts>
    </Frame>
  );
}

export interface FirewallScreenProps extends Common {
  view: FirewallView;
  error: string | null;
  check: { busy: boolean; checked: boolean; failed: boolean };
  actionError: string;
  onContinue: () => void;
  onSkipStep?: () => void;
  onContinueAnyway: () => void;
  onOpenFirewall: () => void;
  onAllowFirewall: () => void;
  onMakePrivate: () => void;
  fix: Fix;
  onCheckAgain: () => void;
  onAllowPublic: () => void;
  onPhoneConnects: () => void;
}

const refresh = <Icon name="refresh" size={16} />;

function CheckAgain({ busy, onClick }: { busy: boolean; onClick: () => void }) {
  return (
    <Button icon={refresh} busy={busy} onClick={onClick}>
      {busy ? "Checking" : "Check again"}
    </Button>
  );
}

function Fallback({ title, children }: { title: string; children: ReactNode }) {
  return (
    <details open className="fr-details fr-fallback">
      <summary>{title}</summary>
      <div className="fr-fallback-body">{children}</div>
    </details>
  );
}

function HandSteps({ steps }: { steps: readonly (readonly [string, string, string])[] }) {
  return (
    <ol className="fr-ol">
      {steps.map(([before, bold, after]) => (
        <li key={bold}>
          {before}
          <b>{bold}</b>
          {after}
        </li>
      ))}
    </ol>
  );
}

function StatusLine({ children, tone = "alert" }: { children: ReactNode; tone?: "alert" | "wait" }) {
  return (
    <p className="fr-status" role="status" aria-live="polite">
      {children && (tone === "alert" ? <Icon name="alert" size={16} /> : <Pulse />)}
      {children}
    </p>
  );
}

export function FirewallScreen(p: FirewallScreenProps) {
  const common = { onSkipSetup: p.onSkipSetup, framed: p.framed };
  const fwSteps = stepsFor(`fw-${p.view}`);
  const byHand = showsHandSteps(p.fix);
  const checkRan = !p.fix.busy && (p.check.busy || p.check.checked);
  const skip = p.onSkipStep && (
    <Button variant="quiet" onClick={p.onSkipStep}>
      Skip for now
    </Button>
  );
  const actionError = p.actionError && (
    <Notice tone="bad" icon={<Icon name="alert" size={20} />} title={p.actionError}>
      Try again, or follow the steps below.
    </Notice>
  );
  const allow = (
    <Button variant="primary" size="large" busy={p.fix.busy} onClick={p.onAllowFirewall}>
      Allow sharebhai
    </Button>
  );
  switch (p.view) {
    case "checking":
    case "skip":
      return (
        <Frame {...common} steps={fwSteps} glow={false} art={<FirewallDialog />}>
          <div className="fr-row">
            <Face state="listening" size={56} />
            <Pulse />
          </div>
          <Title headingRef={p.headingRef}>Checking this PC</Title>
          <p className="fr-lead">Looking at your network and firewall. This moves on by itself.</p>
        </Frame>
      );
    case "explain":
    case "failed":
      return (
        <Frame
          {...common}
          steps={fwSteps}
          glow={false}
          art={byHand || p.view === "failed" ? <FirewallDialog caption="If Windows asks" /> : <UacPrompt />}
        >
          <Title headingRef={p.headingRef}>Let your phone reach this PC</Title>
          <p className="fr-lead">sharebhai adds a firewall rule for Private networks only. Windows asks for your permission once.</p>
          {p.view === "failed" ? (
            <Notice tone="bad" icon={<Icon name="alert" size={20} />} title="Could not open the network address">
              Check this PC is on Wi-Fi, then choose Continue again.
            </Notice>
          ) : (
            <p className="fr-soft">Nothing leaves your Wi-Fi.</p>
          )}
          <Acts>
            {allow}
            {skip}
          </Acts>
          <StatusLine>{fixLine("firewall", p.fix)}</StatusLine>
          {(byHand || p.view === "failed") && (
            <Fallback title="Another way">
              <p className="fr-soft">
                Windows will show its own prompt. Tick <b>Private networks</b>, then choose <b>Allow</b>.
              </p>
              <Button onClick={p.onContinue}>Continue</Button>
            </Fallback>
          )}
        </Frame>
      );
    case "waiting":
      return (
        <Frame {...common} steps={fwSteps} glow={false} art={<FirewallDialog />}>
          <div className="fr-row">
            <Face state="listening" size={56} />
            <Pulse />
          </div>
          <Title headingRef={p.headingRef}>Waiting for Windows</Title>
          <p className="fr-lead">If the prompt appeared, choose Allow with Private networks ticked. This moves on by itself.</p>
          <Acts>
            <Button onClick={p.onPhoneConnects}>My phone can connect, continue</Button>
          </Acts>
        </Frame>
      );
    case "allowed":
      return (
        <Frame
          {...common}
          steps={fwSteps}
          art={
            <DemoPhone size="big">
              <Bhai state="happy" size={64} />
            </DemoPhone>
          }
        >
          <Face state="happy" size={72} />
          <Title headingRef={p.headingRef}>Allowed</Title>
          <p className="fr-lead">Windows will let your phone reach this PC on Private networks.</p>
          <p className="fr-faint fr-foot">Moves on in a moment.</p>
        </Frame>
      );
    case "blocked":
      return (
        <Frame {...common} steps={fwSteps} glow={false} art={<AllowedApps />}>
          {!byHand && <Face state="worried" size={56} />}
          <Title headingRef={p.headingRef}>Windows blocked sharebhai</Title>
          <p className="fr-lead">Your phone cannot reach this PC until sharebhai is allowed on Private networks.</p>
          {allow}
          <StatusLine>{checkRan ? blockedCheckLine(p.check) : fixLine("firewall", p.fix)}</StatusLine>
          {byHand && (
            <>
              {actionError}
              <Fallback title="Do it by hand">
                <HandSteps steps={BLOCKED_STEPS} />
                <div className="fr-row">
                  <Button onClick={p.onOpenFirewall}>Open firewall settings</Button>
                  <CheckAgain busy={p.check.busy} onClick={p.onCheckAgain} />
                </div>
              </Fallback>
            </>
          )}
          <Acts>
            <Button variant="quiet" onClick={p.onContinueAnyway}>
              Continue anyway
            </Button>
          </Acts>
        </Frame>
      );
    case "public":
      return (
        <Frame {...common} steps={fwSteps} glow={false} art={<NetworkProfile />}>
          {!byHand && <Face state="worried" size={56} />}
          <Title headingRef={p.headingRef}>This network is set to Public</Title>
          <p className="fr-lead">Windows keeps phones out on Public networks. If this is your home or office Wi-Fi, make it Private.</p>
          <Button variant="primary" size="large" busy={p.fix.busy} onClick={p.onMakePrivate}>
            Make this network Private
          </Button>
          <StatusLine>{checkRan ? publicCheckLine(p.check) : fixLine("network", p.fix)}</StatusLine>
          {byHand && (
            <>
              {actionError}
              <Fallback title="Do it by hand">
                <HandSteps steps={PUBLIC_STEPS} />
                <CheckAgain busy={p.check.busy} onClick={p.onCheckAgain} />
              </Fallback>
            </>
          )}
          <Acts>
            <LinkButton onClick={p.onAllowPublic}>Share on this public network anyway</LinkButton>
          </Acts>
        </Frame>
      );
  }
}

function QrTile({ src, dim }: { src: string; dim: boolean }) {
  return (
    <div className="fr-qr" data-dim={dim || undefined}>
      <img src={src} width={220} height={220} alt="QR code. Scan it with your phone's camera to connect." />
    </div>
  );
}

export interface QrScreenProps extends Common {
  src: string;
  address: string;
  expired: boolean;
  copied: boolean;
  error: string;
  onCopy: () => void;
  onNewCode: () => void;
  onSkipStep?: () => void;
}

const newCodeIcon = <Icon name="refresh" size={16} />;

export function QrScreen(p: QrScreenProps) {
  const skip = p.onSkipStep && (
    <Button variant="quiet" onClick={p.onSkipStep}>
      Skip for now
    </Button>
  );
  const art = (
    <div className="fr-qrwrap">
      <QrTile src={p.src} dim={p.expired} />
      {p.expired && (
        <span className="fr-qrover">
          <Button variant="primary" size="large" icon={newCodeIcon} onClick={p.onNewCode}>
            New code
          </Button>
        </span>
      )}
    </div>
  );
  return (
    <Frame onSkipSetup={p.onSkipSetup} framed={p.framed} steps={stepsFor("qr")} art={art}>
      <Face state={p.expired ? "sleepy" : "listening"} size={56} />
      <Title headingRef={p.headingRef}>Add your phone</Title>
      <p role="status" aria-live="polite" className="sr-only">
        {p.expired ? "This code expired. Choose New code." : ""}
      </p>
      {p.error && (
        <Notice tone="bad" icon={<Icon name="alert" size={20} />} title={p.error}>
          Choose New code to try again.
        </Notice>
      )}
      {p.expired ? (
        <>
          <p className="fr-lead">This code expired.</p>
          <p className="fr-soft">Codes only last a couple of minutes, so an old photo of the screen can't be used.</p>
          <Acts>
            <Button variant="primary" size="large" icon={newCodeIcon} onClick={p.onNewCode}>
              New code
            </Button>
            {skip}
          </Acts>
        </>
      ) : (
        <>
          <p className="fr-lead">Open your phone camera and scan.</p>
          <p className="fr-soft">Your phone and this PC need to be on the same Wi-Fi.</p>
          <div className="fr-addr">
            <span>{p.address}</span>
            <Button size="compact" icon={<Icon name="copy" size={16} />} onClick={p.onCopy}>
              {p.copied ? "Copied" : "Copy link"}
            </Button>
          </div>
          <StatusLine tone="wait">Waiting for a scan. The code lasts two minutes.</StatusLine>
          <Acts>{skip}</Acts>
        </>
      )}
    </Frame>
  );
}

export function RequestScreen({
  request,
  error,
  busy,
  onAllow,
  onDeny,
  ...c
}: Common & {
  request: { id: string; deviceName: string; code: string };
  error: string;
  busy: "allow" | "deny" | null;
  onAllow: () => void;
  onDeny: () => void;
}) {
  return (
    <Frame
      {...c}
      steps={stepsFor("request")}
      art={
        <DemoPhone size="huge">
          <span className="fr-stack fr-tight">
            <Bhai state="listening" size={50} />
            <span className="fr-minicode">{request.code}</span>
          </span>
        </DemoPhone>
      }
    >
      <Face state="surprised" size={64} />
      <Title headingRef={c.headingRef}>{request.deviceName} wants to connect</Title>
      <p className="fr-lead">Does your phone show this code?</p>
      <BigCode value={request.code} label="Pairing code" />
      {error && (
        <Notice tone="bad" icon={<Icon name="alert" size={20} />} title={error}>
          Choose Allow or Deny again.
        </Notice>
      )}
      <Acts>
        <Button variant="primary" size="large" icon={<Icon name="check" size={16} />} busy={busy === "allow"} disabled={busy === "deny"} onClick={onAllow}>
          Allow
        </Button>
        <Button size="large" busy={busy === "deny"} disabled={busy === "allow"} onClick={onDeny}>
          Deny
        </Button>
      </Acts>
    </Frame>
  );
}

export function ConnectedScreen({
  name,
  fingerprint,
  onDone,
  headingRef,
  framed,
}: {
  name: string;
  fingerprint: string | null;
  onDone: () => void;
  headingRef?: Ref<HTMLHeadingElement>;
  framed?: boolean;
}) {
  return (
    <Frame
      framed={framed}
      art={
        <div className="fr-row fr-row-center">
          <DemoPc>
            <Bhai state="happy" size={60} />
          </DemoPc>
          <Pulse />
          <DemoPhone size="mid">
            <Bhai state="happy" size={46} />
          </DemoPhone>
        </div>
      }
    >
      <Face state="wink" size={72} />
      <Title headingRef={headingRef}>{name} is connected</Title>
      <p className="fr-lead" role="status">
        You can send text, links and files between {name} and this PC now.
      </p>
      <div>
        <div className="fr-cap">This PC's fingerprint</div>
        {fingerprint ? <Fingerprint value={fingerprint} /> : <p className="fr-faint">Fingerprint not ready yet. It appears once HTTPS is on.</p>}
      </div>
      <Acts>
        <Button variant="primary" size="large" onClick={onDone}>
          Done
        </Button>
      </Acts>
    </Frame>
  );
}

export function TourOfferScreen({
  onTake,
  onNotNow,
  headingRef,
}: {
  onTake: () => void;
  onNotNow: () => void;
  headingRef?: Ref<HTMLHeadingElement>;
}) {
  return (
    <Frame onEscape={onNotNow} art={<CapsuleLine state="wink" line="Pixel 8 is connected" />}>
      <Face state="happy" size={72} />
      <Title headingRef={headingRef}>You are all set</Title>
      <p className="fr-lead">Want a 30 second tour of what the island can do?</p>
      <Acts>
        <Button variant="primary" size="large" onClick={onTake}>
          Take a quick tour
        </Button>
        <Button variant="quiet" onClick={onNotNow}>
          Not now
        </Button>
      </Acts>
    </Frame>
  );
}

export function TourCardScreen({
  index,
  onNext,
  onSkip,
  headingRef,
}: {
  index: 1 | 2 | 3 | 4;
  onNext: () => void;
  onSkip: () => void;
  headingRef?: Ref<HTMLHeadingElement>;
}) {
  const card = TOUR_CARDS[index - 1];
  const Demo = TOUR_DEMOS[index - 1];
  const last = index === TOUR_CARDS.length;
  return (
    <Frame onEscape={onSkip} steps={{ current: index, total: TOUR_CARDS.length, caption: "tour" }} art={<Demo />}>
      <p className="sr-only" role="status" aria-live="polite">
        {`Tour, card ${index} of ${TOUR_CARDS.length}: ${card.title}`}
      </p>
      <Title headingRef={headingRef}>{card.title}</Title>
      <p className="fr-lead">{card.line}</p>
      <Acts>
        <Button variant="primary" size="large" onClick={onNext}>
          {last ? "Done" : "Next"}
        </Button>
        {!last && (
          <Button variant="quiet" onClick={onSkip}>
            Skip tour
          </Button>
        )}
      </Acts>
    </Frame>
  );
}
