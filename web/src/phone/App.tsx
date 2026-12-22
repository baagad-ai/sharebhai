import { Suspense, useEffect, useState, useSyncExternalStore } from "react";
import { HomeScreen } from "./home";
import { PairView, SecureDone } from "./lazyScreens";
import { holdsPairView } from "./logic";
import { canSend } from "./pairing";
import { secureDoneFlag } from "./secureDoneFlag";
import { useSecureInfo } from "./secureInfo";
import { useSession } from "./useSession";

const SESSION = "ps_session";
const SETTLE_MS = 700;

function useSettled(waiting: boolean): boolean {
  const [done, setDone] = useState(false);
  useEffect(() => {
    if (!waiting) return setDone(false);
    const id = setTimeout(() => setDone(true), SETTLE_MS);
    return () => clearTimeout(id);
  }, [waiting]);
  return done;
}

export function App() {
  const session = useSession();
  const [returning] = useState(() => localStorage.getItem(SESSION) !== null);
  const connected = canSend(session.state);
  const secureState = useSecureInfo(connected);
  const secureDone = useSyncExternalStore(secureDoneFlag.subscribe, secureDoneFlag.pending) && location.protocol === "https:";
  const phase = session.state.phase;
  const reconnecting = holdsPairView(returning, phase);
  const settled = useSettled(reconnecting);
  if (secureDone && phase === "connected") {
    return (
      <Suspense fallback={null}>
        <SecureDone name={session.state.name} onDone={() => secureDoneFlag.clear()} />
      </Suspense>
    );
  }
  if (phase === "connected" || phase === "reconnecting") {
    return <HomeScreen session={session} secureState={secureState} />;
  }
  if (reconnecting && !settled) return <HomeScreen session={session} secureState={secureState} />;
  return (
    <Suspense fallback={null}>
      <PairView state={session.state} />
    </Suspense>
  );
}
