import type { ReactElement } from "react";
import { HomeScreen } from "./home";
import { PairView } from "./pair";
import { SecureDone } from "./SecureDone";
import { SecureFlow } from "./secure";
import type { FlowState } from "./secureFlow";
import { AWAY_FEED, FEED, HTTPS_DOWN, INFO, NOW, SEARCHABLE, UPLOADS, session } from "./fixtures";

export interface PhoneState {
  id: string;
  row: string;
  title: string;
  node: ReactElement;
  trust?: "hang" | "fail";
}

const secured = { info: INFO, why: "" };
const plain = { info: INFO, why: "" };
const flow = (step: FlowState["step"], platform: FlowState["platform"] = "android", stopped?: true): FlowState => ({ step, platform, fingerprint: INFO.fingerprintShort, stopped });
const autoOn = { available: true, pref: "on" as const, blocked: false, allow: () => undefined, setOn: () => undefined };
const noop = () => undefined;
const secure = (f: FlowState) => <SecureFlow info={INFO} initial={null} seed={f} onClose={noop} />;

export const PHONE_STATES: PhoneState[] = [
  { id: "f1", row: "F1", title: "Scan the code", node: <PairView state={{ phase: "scan" }} /> },
  { id: "f2", row: "F2", title: "Asking your PC", node: <PairView state={{ phase: "requesting" }} elapsedMs={1000} /> },
  { id: "f2-slow", row: "F2", title: "Asking your PC, slow", node: <PairView state={{ phase: "requesting" }} elapsedMs={9000} /> },
  { id: "f3", row: "F3", title: "Waiting for Allow", node: <PairView state={{ phase: "waiting", code: "4719" }} onCancel={noop} /> },
  { id: "f4", row: "F4", title: "Your PC said no", node: <PairView state={{ phase: "scan", reason: "The PC owner said no. Scan the code again to retry." }} /> },
  { id: "f5", row: "F5", title: "Code expired", node: <PairView state={{ phase: "scan", reason: "The request expired. Scan the code again." }} /> },
  { id: "f6", row: "F6", title: "Can't reach your PC", node: <PairView state={{ phase: "scan", reason: "Could not reach your PC. Check that both are on the same Wi-Fi, then scan again." }} /> },
  { id: "f7", row: "F7", title: "Connected, nothing yet", node: <HomeScreen session={session({ items: [] })} secureState={secured} seed={{ secure: true, offer: true, now: NOW }} /> },
  { id: "f8", row: "F8", title: "Home with history", node: <HomeScreen session={session()} secureState={secured} seed={{ secure: true, now: NOW, states: { 3: "copied" } }} /> },
  { id: "f9", row: "F9", title: "Sending files", node: <HomeScreen session={session({ uploads: UPLOADS, items: [] })} secureState={secured} seed={{ secure: true, now: NOW, composing: true }} /> },
  { id: "f10", row: "F10", title: "Search history", node: <HomeScreen session={session({ items: SEARCHABLE })} secureState={secured} seed={{ secure: true, now: NOW, searching: true, q: "invoice" }} /> },
  { id: "f10-none", row: "F10", title: "No matches", node: <HomeScreen session={session({ items: SEARCHABLE })} secureState={secured} seed={{ secure: true, now: NOW, searching: true, q: "invoce" }} /> },
  { id: "f10-empty", row: "F10", title: "Search, empty history", node: <HomeScreen session={session({ items: [] })} secureState={secured} seed={{ secure: true, now: NOW, searching: true }} /> },
  { id: "f11", row: "F11", title: "PC out of reach", node: <HomeScreen session={session({ state: { phase: "reconnecting" }, items: AWAY_FEED })} secureState={plain} seed={{ secure: false, now: NOW + 3_540_000 }} /> },
  { id: "f12", row: "F12", title: "Copy fallback on plain HTTP", node: <HomeScreen session={session({ state: { phase: "connected", name: "iPhone" }, items: FEED.slice(0, 1) })} secureState={plain} seed={{ secure: false, now: NOW, states: { 1: "selected" }, hint: true, paste: "Your clipboard has no text." }} /> },
  { id: "f13", row: "F13", title: "Connection sheet", node: <HomeScreen session={session({ state: { phase: "connected", name: "iPhone" } })} secureState={plain} seed={{ secure: false, now: NOW, sheet: true }} /> },
  { id: "f13-down", row: "F13", title: "Connection sheet, HTTPS down", node: <HomeScreen session={session({ state: { phase: "connected", name: "iPhone" } })} secureState={{ info: null, why: HTTPS_DOWN }} seed={{ secure: false, now: NOW, sheet: true }} /> },
  { id: "f14", row: "F14", title: "Connection sheet, secured", node: <HomeScreen session={session()} secureState={secured} seed={{ secure: true, now: NOW, sheet: true, auto: autoOn, clip: true }} /> },
  { id: "f15", row: "F15", title: "Secure 1: why", node: secure(flow("intro")), trust: "hang" },
  { id: "f16", row: "F16", title: "Secure 2: check the fingerprint", node: secure(flow("check")), trust: "hang" },
  { id: "f16-stop", row: "F16", title: "Secure: stop", node: secure(flow("check", "android", true)), trust: "hang" },
  { id: "f17", row: "F17", title: "Secure 3: install, Android", node: secure(flow("install")), trust: "hang" },
  { id: "f17-ios", row: "F17", title: "Secure 3: install, iPhone", node: secure(flow("install", "ios")), trust: "hang" },
  { id: "f18", row: "F18", title: "Secure 4: open the secure address", node: secure(flow("open")), trust: "hang" },
  { id: "f18-untrusted", row: "F18", title: "Secure 4: not trusted yet", node: secure(flow("open")), trust: "fail" },
  { id: "f19", row: "F19", title: "Secure done", node: <SecureDone name="Pixel 8" onDone={noop} /> },
];
