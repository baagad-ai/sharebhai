/** Helpers for the "Secure this device" flow. Pure where possible so they can be tested. */

export type Platform = "android" | "ios" | "other";

export interface SecureInfo {
  fingerprintShort: string;
  fingerprintSha256: string;
  httpsUrl: string;
  caDownloadUrl: string;
  profileUrl: string;
}

/** Only used to choose which steps to show first. The user can switch. */
export function detectPlatform(ua: string, maxTouchPoints = 0): Platform {
  if (/Android/i.test(ua)) return "android";
  if (/iPhone|iPad|iPod/i.test(ua)) return "ios";
  // iPadOS 13+ reports itself as a Mac.
  if (/Macintosh/i.test(ua) && maxTouchPoints > 1) return "ios";
  return "other";
}

/** The code after "#h=" in a location hash, or null. */
export function handoffFromHash(hash: string): string | null {
  const m = /[#&]h=([^&]+)/.exec(hash);
  return m ? decodeURIComponent(m[1]) : null;
}

export async function fetchSecureInfo(): Promise<SecureInfo | null> {
  try {
    const r = await fetch("/api/secure/info");
    return r.ok ? ((await r.json()) as SecureInfo) : null;
  } catch {
    return null;
  }
}

export type SecureInfoResult = { ok: true; info: SecureInfo } | { ok: false; error: string };

export async function loadSecureInfo(): Promise<SecureInfoResult> {
  try {
    const r = await fetch("/api/secure/info");
    if (r.ok) return { ok: true, info: (await r.json()) as SecureInfo };
    return { ok: false, error: (await r.text()) || "Secure sharebhai is not available on this PC." };
  } catch {
    return { ok: false, error: "Could not reach your PC. Check it is on and on this Wi-Fi, then try again." };
  }
}

export type HandoffResult = { ok: true; url: string } | { ok: false; error: string };

/** Ask the PC for a one-time code and the https address to open with it. */
export async function requestHandoff(sessionToken: string): Promise<HandoffResult> {
  try {
    const r = await fetch("/api/secure/handoff", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token: sessionToken }),
    });
    if (!r.ok) return { ok: false, error: (await r.text()) || "The PC refused this. Scan a new code from sharebhai on the PC." };
    const j = (await r.json()) as { url: string };
    return { ok: true, url: j.url };
  } catch {
    return { ok: false, error: "Could not reach your PC. Check it is on and on this Wi-Fi, then try again." };
  }
}

export type ClaimResult = { ok: true; sessionToken: string } | { ok: false; error: string };

/** On the https page: trade the one-time code for this device's session token. */
export async function claimHandoff(code: string): Promise<ClaimResult> {
  try {
    const r = await fetch("/api/secure/claim", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ code }),
    });
    if (!r.ok) return { ok: false, error: (await r.text()) || "The PC refused it" };
    const j = (await r.json()) as { sessionToken: string };
    return { ok: true, sessionToken: j.sessionToken };
  } catch {
    return { ok: false, error: "Could not reach your PC" };
  }
}
