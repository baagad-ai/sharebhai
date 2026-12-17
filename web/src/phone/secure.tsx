import { useCallback, useEffect, useReducer, useRef, useState, type ReactNode } from "react";
import { copyViaCommand } from "../shared/copy";
import { Bhai, BHAI_LABEL, Button, Fingerprint, Icon, Notice, Segmented, Steps, type BhaiState } from "../ui";
import { detectPlatform, loadSecureInfo, requestHandoff, type SecureInfo } from "./secureApi";
import { clearFlow, flowReducer, markSecured, saveFlow, welcomeBack, type FlowState, type Step } from "./secureFlow";
import { useTrust } from "./useTrust";
import { Body, Center, Foot, Heading, HTTP_CHIP, Lead, Screen } from "./Shell";
import styles from "./secure.module.css";

const SESSION = "ps_session";

export interface SecureState {
  info: SecureInfo | null;
  why: string;
}

export function useSecureInfo(connected: boolean): SecureState {
  const [state, setState] = useState<SecureState>({ info: null, why: "" });
  const onHttps = location.protocol === "https:";
  useEffect(() => {
    if (onHttps || !connected) return;
    void loadSecureInfo().then((r) => setState(r.ok ? { info: r.info, why: "" } : { info: null, why: r.error }));
  }, [onHttps, connected]);
  return state;
}

async function crossToHttps(): Promise<string> {
  const token = localStorage.getItem(SESSION);
  if (!token) return "This device is not connected. Scan the code again.";
  const r = await requestHandoff(token);
  if (!r.ok) return r.error;
  markSecured(localStorage, Date.now());
  clearFlow(localStorage);
  location.href = r.url;
  return "";
}

function useCrossOnce(go: boolean) {
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const started = useRef(false);
  const run = useCallback(async () => {
    setBusy(true);
    setError("");
    const e = await crossToHttps();
    setBusy(false);
    setError(e);
  }, []);
  useEffect(() => {
    if (!go || started.current) return;
    started.current = true;
    void run();
  }, [go, run]);
  return { error, busy, run };
}

function startDownload(url: string, name: string) {
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
}

function Address({ value }: { value: string }) {
  const [state, setState] = useState<"idle" | "copied" | "selected">("idle");
  const text = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (state !== "selected" || !text.current) return;
    const range = document.createRange();
    range.selectNodeContents(text.current);
    const sel = window.getSelection();
    sel?.removeAllRanges();
    sel?.addRange(range);
  }, [state]);
  useEffect(() => {
    if (state !== "copied") return;
    const id = setTimeout(() => setState("idle"), 1600);
    return () => clearTimeout(id);
  }, [state]);
  return (
    <div className={styles.address} data-ui="address">
      <span ref={text} className={styles.addr}>
        {value}
      </span>
      <div className={styles.acts}>
        <Button size="touch" variant={state === "copied" ? "done" : "glass"} icon={state === "copied" ? undefined : <Icon name="copy" size={16} />} onClick={() => setState(copyViaCommand(value) ? "copied" : "selected")}>
          {state === "copied" ? "Copied" : "Copy"}
        </Button>
      </div>
      {state === "selected" && <p className={styles.sub}>Selected. Tap Copy in the menu that appears, or press and hold it.</p>}
    </div>
  );
}

function FlowScreen({ face, step, children }: { face: BhaiState; step?: number; children: ReactNode }) {
  return (
    <Screen face={face} label="Securing this device" chip={HTTP_CHIP}>
      <Body>
        {step !== undefined && <Steps current={step} total={4} caption="setup" />}
        {children}
      </Body>
    </Screen>
  );
}

export interface SecureFlowProps {
  info: SecureInfo;
  initial: FlowState | null;
  onClose: () => void;
  seed?: FlowState;
}

export function SecureFlow({ info, initial, onClose, seed }: SecureFlowProps) {
  const [flow, dispatch] = useReducer(
    flowReducer,
    initial ?? seed ?? { step: "intro", platform: detectPlatform(navigator.userAgent, navigator.maxTouchPoints), fingerprint: info.fingerprintShort },
  );
  const [welcome, setWelcome] = useState(initial !== null);
  const { step, platform, stopped } = flow;
  const { trust, checking, returned, recheck } = useTrust(info.httpsUrl, step !== "intro", initial !== null);
  const { error, busy, run: open } = useCrossOnce(trust === "yes" && !stopped);
  const ios = platform === "ios";
  const notTrusted = trust === "no" && (step === "open" || returned);
  const go = (next: Step) => {
    setWelcome(false);
    dispatch({ type: "goto", step: next });
  };

  useEffect(() => {
    saveFlow(localStorage, flow, Date.now());
  }, [flow]);

  useEffect(() => {
    if (step !== "intro") void recheck();
  }, [step, recheck]);

  const leave = () => {
    clearFlow(localStorage);
    onClose();
  };

  const note = notTrusted ? (
    <Notice tone="warn" title={welcome ? "Welcome back. Not trusted yet" : "Not trusted yet"} icon={<Icon name="alert" />}>
      This phone does not trust your PC's certificate yet. Install it in Settings, then come back here. You are still on this step.
    </Notice>
  ) : welcome && step !== "intro" ? (
    <Notice tone="info" title="Welcome back" icon={<Icon name="hand" />}>
      {welcomeBack(step).replace(/^Welcome back\.\s*/, "")}
    </Notice>
  ) : null;

  if (stopped) {
    return (
      <FlowScreen face="worried">
        <Center top="stop">
          <Bhai state="worried" size={120} label={BHAI_LABEL.worried} />
          <Heading>Stop. Install nothing.</Heading>
          <Lead>The fingerprints are different, so something else on this Wi-Fi may be answering instead of your PC. Do not install the certificate.</Lead>
        </Center>
        <Foot>
          <Button size="touch" variant="glass" wide onClick={() => go("check")}>
            Check the fingerprint again
          </Button>
          <Button size="touch" variant="quiet" wide onClick={leave}>
            Not now
          </Button>
        </Foot>
      </FlowScreen>
    );
  }

  if (trust === "yes") {
    return (
      <Screen face="happy" label="This phone is secure" chip={HTTP_CHIP}>
        <Body>
          <Center top="done">
            <Bhai state="happy" size={120} label={BHAI_LABEL.happy} />
            <Heading>This phone is secure</Heading>
            <Lead>It trusts your PC now. Opening the secure address. You stay connected as the same device, so your PC does not ask again.</Lead>
          </Center>
          {error && (
            <Notice tone="warn" title="Could not open it" icon={<Icon name="alert" />}>
              {error}
            </Notice>
          )}
          {error && (
            <Foot>
              <Button size="touch" variant="primary" wide disabled={busy} icon={<Icon name="open" size={16} />} onClick={open}>
                Open secure address
              </Button>
            </Foot>
          )}
        </Body>
      </Screen>
    );
  }

  if (step === "intro") {
    return (
      <FlowScreen face="rest" step={1}>
        <Heading>Secure this device</Heading>
        <Lead>Right now this phone talks to your PC over plain HTTP, so anyone on your Wi-Fi could read what you send.</Lead>
        <ul className={styles.list}>
          <li>Proof that you are talking to your PC</li>
          <li>Paste and auto-send can read the clipboard</li>
          <li>Nothing leaves your Wi-Fi</li>
        </ul>
        <Foot>
          <Button size="touch" variant="primary" wide onClick={() => go("check")}>
            Start, about two minutes
          </Button>
          <Button size="touch" variant="quiet" wide onClick={leave}>
            Not now
          </Button>
        </Foot>
      </FlowScreen>
    );
  }

  if (step === "check") {
    return (
      <FlowScreen face="glance" step={2}>
        {note}
        <Heading>Check the fingerprint</Heading>
        <Lead>Open the island on your PC and look under Security. Only go on if both match.</Lead>
        <Fingerprint value={info.fingerprintShort} size="lg" />
        <Notice tone="warn" title="If they differ" icon={<Icon name="alert" />}>
          Stop here and do not install anything. Something on this Wi-Fi may be listening.
        </Notice>
        <Foot>
          <Button size="touch" variant="primary" wide onClick={() => go("install")}>
            They match
          </Button>
          <Button size="touch" variant="glass" wide onClick={() => dispatch({ type: "differ" })}>
            They are different
          </Button>
        </Foot>
      </FlowScreen>
    );
  }

  const download = ios ? { url: info.profileUrl, name: "sharebhai.mobileconfig", what: "profile" } : { url: info.caDownloadUrl, name: "sharebhai-ca.crt", what: "certificate" };

  if (step === "install") {
    return (
      <FlowScreen face="busy" step={3}>
        {note}
        <Heading>Install the certificate</Heading>
        <div className={styles.seg}>
          <Segmented
            label="Phone type"
            size="touch"
            value={ios ? "ios" : "android"}
            options={[
              { value: "android", label: "Android" },
              { value: "ios", label: "iPhone and iPad" },
            ]}
            onChange={(v) => dispatch({ type: "platform", platform: v === "ios" ? "ios" : "android" })}
          />
        </div>
        <Button size="touch" variant="primary" wide icon={<Icon name="download" size={16} />} onClick={() => startDownload(download.url, download.name)}>
          {notTrusted ? `Download ${download.what} again` : `Download ${download.what}`}
        </Button>
        <ol className={styles.list} data-ordered>
          {ios ? (
            <>
              <li>In Safari, tap Download profile, then Allow.</li>
              <li>
                Open <b>Settings</b>, tap <b>Profile Downloaded</b>, then <b>Install</b>, and enter your passcode.
              </li>
              <li>
                <b>Settings › General › About › Certificate Trust Settings</b>: turn on full trust for sharebhai local CA.
              </li>
            </>
          ) : (
            <>
              <li>
                Open <b>Settings › Security › Encryption and credentials</b>.
              </li>
              <li>
                Tap <b>Install a certificate › CA certificate</b>.
              </li>
              <li>
                Pick <b>sharebhai-ca.crt</b> from Downloads.
              </li>
            </>
          )}
        </ol>
        <Foot>
          <Button size="touch" variant="glass" wide onClick={() => go("open")}>
            I installed it
          </Button>
          <Button size="touch" variant="quiet" wide onClick={() => go("check")}>
            Back
          </Button>
        </Foot>
      </FlowScreen>
    );
  }

  return (
    <FlowScreen face="rest" step={4}>
      {note}
      <Heading>Open the secure address</Heading>
      <Address value={info.httpsUrl} />
      <Lead>
        {notTrusted
          ? "Once this phone trusts your PC, this page opens the secure address for you."
          : "When it opens, this page comes back with a lock next to Connected."}
      </Lead>
      {error && (
        <Notice tone="warn" title="Could not open it" icon={<Icon name="alert" />}>
          {error}
        </Notice>
      )}
      <Foot>
        {notTrusted ? (
          <>
            <Button size="touch" variant="primary" wide icon={<Icon name="download" size={16} />} onClick={() => startDownload(download.url, download.name)}>
              Download {download.what} again
            </Button>
            <Button size="touch" variant="glass" wide disabled={checking} onClick={() => void recheck()}>
              {checking ? "Checking" : "Check again"}
            </Button>
            <Button size="touch" variant="glass" wide onClick={() => go("install")}>
              Show the install steps
            </Button>
            <Button size="touch" variant="quiet" wide onClick={() => void open()}>
              Open the address anyway
            </Button>
          </>
        ) : (
          <Button size="touch" variant="primary" wide disabled={busy} icon={<Icon name="open" size={16} />} onClick={() => void open()}>
            Open secure address
          </Button>
        )}
        <Button size="touch" variant="quiet" wide onClick={() => go("install")}>
          Back
        </Button>
      </Foot>
    </FlowScreen>
  );
}

export function SecuredElsewhere({ onStay }: { onStay: () => void }) {
  const { error, busy, run } = useCrossOnce(true);
  return (
    <Screen face="happy" label="This phone is secure" chip={HTTP_CHIP}>
      <Body>
        <Center top="done">
          <Bhai state="happy" size={120} label={BHAI_LABEL.happy} />
          <Heading>This phone is secure now</Heading>
          <Lead>Opening the secure version of sharebhai. If nothing happens, tap Open secure sharebhai. You stay connected as the same device.</Lead>
        </Center>
        {error && (
          <Notice tone="warn" title="Could not open it" icon={<Icon name="alert" />}>
            {error}
          </Notice>
        )}
        <Foot>
          <Button size="touch" variant="primary" wide disabled={busy} icon={<Icon name="lock" size={16} />} onClick={() => void run()}>
            Open secure sharebhai
          </Button>
          <Button size="touch" variant="quiet" wide onClick={onStay}>
            Stay on plain HTTP
          </Button>
        </Foot>
      </Body>
    </Screen>
  );
}
