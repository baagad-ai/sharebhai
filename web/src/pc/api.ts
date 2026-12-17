import type { BhaiEnergy, PcState, RotatingLine, SecureSummary } from "./types";

export type PostResult = { ok: true; response: Response } | { ok: false; error: string; status?: number };

/** Every POST needs the X-PS header or the server refuses it. */
export async function post(path: string, body?: unknown): Promise<PostResult> {
  const headers: Record<string, string> = { "X-PS": "1" };
  const init: RequestInit = { method: "POST", headers };
  if (body !== undefined) {
    headers["Content-Type"] = "application/json";
    init.body = JSON.stringify(body);
  }
  let response: Response;
  try {
    response = await fetch(path, init);
  } catch {
    return { ok: false, error: "Could not reach sharebhai on this PC. Quit it from the tray and open it again." };
  }
  if (!response.ok) {
    return { ok: false, error: (await response.text()) || "That did not finish. Try again.", status: response.status };
  }
  return { ok: true, response };
}

export async function fetchState(): Promise<PcState | null> {
  try {
    const r = await fetch("/pc/api/state");
    return r.ok ? ((await r.json()) as PcState) : null;
  } catch {
    return null;
  }
}

export async function fetchSecure(): Promise<SecureSummary | null> {
  try {
    const r = await fetch("/pc/api/secure");
    return r.ok ? ((await r.json()) as SecureSummary) : null;
  } catch {
    return null;
  }
}

const id = encodeURIComponent;

export const approve = (requestId: string) => post(`/pc/api/pairing/${id(requestId)}/approve`);
export const deny = (requestId: string) => post(`/pc/api/pairing/${id(requestId)}/deny`);
export const renameDevice = (deviceId: string, name: string) =>
  post(`/pc/api/devices/${id(deviceId)}/rename`, { name });
export const revoke = (deviceId: string) => post(`/pc/api/devices/${id(deviceId)}/revoke`);
export const refreshPairing = () => post("/pc/api/pairing/refresh");
export const choosePick = (target: string | null) => post("/pc/api/pick", { target });
export const sendText = (text: string) => post("/pc/api/text", { text });
export const sendClipboard = () => post("/pc/api/clipboard/send");
export const updateSettings = (s: {
  pcClipboardPush?: boolean;
  phoneClipboardToPc?: boolean;
  setupDone?: boolean;
  retentionDays?: number;
  retentionCount?: number;
  maxFileBytes?: number;
  explorerMenu?: boolean;
  startWithWindows?: boolean;
  showBhai?: boolean;
  bhaiEnergy?: BhaiEnergy;
  rotatingLine?: Partial<RotatingLine>;
  lastWinkAt?: number;
  lastTipAt?: number;
}) =>
  post("/pc/api/settings", s);
export const regenerateSecure = () => post("/pc/api/secure/regenerate");
