import { useEffect, useState } from "react";
import { BigCode, Bhai, Button, Icon, Notice } from "../ui";
import { FindCode, PcArt } from "./help";
import { pairReason, slowConnect } from "./logic";
import { cancelWaiting } from "./pairApi";
import type { PairState } from "./pairing";
import { Body, Center, Foot, Heading, Lead, Screen } from "./Shell";
import styles from "./pair.module.css";

function useElapsed(): number {
  const [ms, setMs] = useState(0);
  useEffect(() => {
    const start = Date.now();
    const id = setInterval(() => setMs(Date.now() - start), 1000);
    return () => clearInterval(id);
  }, []);
  return ms;
}

export function Asking({ title, elapsedMs }: { title: string; elapsedMs: number }) {
  const slow = slowConnect(elapsedMs);
  return (
    <Screen face="busy" label={title} dim>
      <Body>
        <Center top="asking">
          <Bhai state="busy" size={120} label="Busy" />
          <Heading>{title}</Heading>
          <Lead>This usually takes a second.</Lead>
        </Center>
        {slow && (
          <Foot>
            <Notice tone="warn" title={slow.title} icon={<Icon name="wifi" />}>
              {slow.body}
            </Notice>
          </Foot>
        )}
      </Body>
    </Screen>
  );
}

function AskingLive({ title }: { title: string }) {
  return <Asking title={title} elapsedMs={useElapsed()} />;
}

export function Waiting({ code, onCancel }: { code: string; onCancel: () => void }) {
  return (
    <Screen face="listening" label="Waiting for your PC" dim>
      <Body>
        <Center top="waiting">
          <Bhai state="listening" size={120} label="Listening" />
          <Heading>Waiting for Allow on your PC</Heading>
          <div className={styles.code}>
            <BigCode value={code} label="Code" />
          </div>
          <Lead>Does your PC show {code}? Then tap Allow there.</Lead>
        </Center>
        <Foot center>
          <Button size="touch" variant="quiet" onClick={onCancel}>
            Cancel
          </Button>
        </Foot>
      </Body>
    </Screen>
  );
}

async function cancelAndReload(): Promise<void> {
  await cancelWaiting(localStorage);
  location.reload();
}

function Ended({ face, title, lead }: { face: "worried" | "sleepy"; title: string; lead: string }) {
  return (
    <Screen face={face} label={title} dim>
      <Body>
        <Center top="asking">
          <Bhai state={face} size={120} label={face === "worried" ? "Worried" : "Sleepy"} />
          <Heading>{title}</Heading>
          <Lead>{lead}</Lead>
        </Center>
      </Body>
    </Screen>
  );
}

export function PairView({ state, elapsedMs, onCancel = cancelAndReload }: { state: PairState; elapsedMs?: number; onCancel?: () => void }) {
  if (state.phase === "requesting" || state.phase === "connecting") {
    const title = state.phase === "connecting" ? "Connecting to your PC" : "Asking your PC";
    return elapsedMs === undefined ? <AskingLive title={title} /> : <Asking title={title} elapsedMs={elapsedMs} />;
  }
  if (state.phase === "waiting") return <Waiting code={state.code} onCancel={onCancel} />;
  const r = pairReason(state.phase === "scan" ? state.reason : undefined);
  if (r.kind === "denied") {
    return (
      <Ended
        face="worried"
        title="Your PC said no"
        lead="Nothing was shared. If that was a mistake, show a new code on your PC and scan it again with this phone's camera."
      />
    );
  }
  if (r.kind === "expired") {
    return (
      <Ended
        face="sleepy"
        title="That code expired"
        lead="Codes only last a couple of minutes. On your PC, press New code, then scan it again with this phone's camera."
      />
    );
  }
  if (r.kind === "unreachable") {
    return (
      <Ended
        face="worried"
        title="Can't reach your PC"
        lead={r.note ?? "Could not reach your PC. Check that both are on the same Wi-Fi, then scan again."}
      />
    );
  }
  return (
    <Screen face="sleepy" label="Scan on your PC" dim>
      <Body>
        <Center>
          <PcArt />
          <Heading>Scan the code on your PC</Heading>
          <Lead>
            Open the camera on this phone and point it at the code in sharebhai on your PC.
            {r.note ? ` ${r.note}` : ""}
          </Lead>
        </Center>
        <FindCode />
      </Body>
    </Screen>
  );
}
