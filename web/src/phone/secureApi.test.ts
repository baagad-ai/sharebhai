import { afterEach, describe, expect, it, vi } from "vitest";
import { detectPlatform, handoffFromHash, loadSecureInfo } from "./secureApi";

describe("detectPlatform", () => {
  it("picks Android and iOS from the user agent", () => {
    expect(detectPlatform("Mozilla/5.0 (Linux; Android 14; Pixel 8) Chrome/120")).toBe("android");
    expect(detectPlatform("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)")).toBe("ios");
    expect(detectPlatform("Mozilla/5.0 (X11; Linux x86_64)")).toBe("other");
  });
  it("treats a touch Mac as an iPad", () => {
    const mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)";
    expect(detectPlatform(mac, 5)).toBe("ios");
    expect(detectPlatform(mac, 0)).toBe("other");
  });
});

describe("handoffFromHash", () => {
  it("reads the code", () => {
    expect(handoffFromHash("#h=abc_-1")).toBe("abc_-1");
    expect(handoffFromHash("#x=1&h=zz")).toBe("zz");
  });
  it("returns null when there is none", () => {
    expect(handoffFromHash("")).toBeNull();
    expect(handoffFromHash("#t=abc")).toBeNull();
  });
});

describe("loadSecureInfo", () => {
  afterEach(() => vi.unstubAllGlobals());
  it("returns the info when the PC has the secure address running", async () => {
    const info = { fingerprintShort: "A", fingerprintSha256: "B", httpsUrl: "https://x", caDownloadUrl: "c", profileUrl: "p" };
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(JSON.stringify(info), { status: 200 })));
    expect(await loadSecureInfo()).toEqual({ ok: true, info });
  });
  it("keeps the PC's own text when HTTPS is down", async () => {
    const why = "The secure address is not running on this PC. On the PC, quit sharebhai from the tray and open it again.";
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(why, { status: 503 })));
    expect(await loadSecureInfo()).toEqual({ ok: false, error: why });
  });
  it("says the PC could not be reached when the request fails", async () => {
    vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new Error("down")));
    const r = await loadSecureInfo();
    expect(r.ok).toBe(false);
  });
});
