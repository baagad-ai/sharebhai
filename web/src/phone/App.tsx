import { useSyncExternalStore } from "react";
import { HomeScreen } from "./home";
import { PairView } from "./pair";
import { canSend } from "./pairing";
import { SecureDone } from "./SecureDone";
import { secureDoneFlag } from "./secureDoneFlag";
import { useSecureInfo } from "./secure";
import { useSession } from "./useSession";

export function App() {
  const session = useSession();
  const connected = canSend(session.state);
  const secureState = useSecureInfo(connected);
  const secureDone = useSyncExternalStore(secureDoneFlag.subscribe, secureDoneFlag.pending) && location.protocol === "https:";
  if (secureDone && session.state.phase === "connected") {
    return <SecureDone name={session.state.name} onDone={() => secureDoneFlag.clear()} />;
  }
  if (session.state.phase === "connected" || session.state.phase === "reconnecting") {
    return <HomeScreen session={session} secureState={secureState} />;
  }
  return <PairView state={session.state} />;
}
