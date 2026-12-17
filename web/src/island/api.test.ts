import { afterEach, describe, expect, it, vi } from "vitest";
import { fileExists, openUrl, retryItem } from "./api";

function mockFetch(response: Response) {
  const spy = vi.fn().mockResolvedValue(response);
  vi.stubGlobal("fetch", spy);
  return spy;
}

afterEach(() => vi.unstubAllGlobals());

describe("retryItem", () => {
  it("posts to the item's retry route with the X-PS header", async () => {
    const spy = mockFetch(new Response(null, { status: 204 }));
    const r = await retryItem(42);
    expect(r.ok).toBe(true);
    expect(spy).toHaveBeenCalledWith("/pc/api/items/42/retry", {
      method: "POST",
      headers: { "X-PS": "1" },
    });
  });

  it("returns the server's plain sentence when the file is gone", async () => {
    mockFetch(new Response("That file is no longer on this PC.", { status: 410 }));
    const r = await retryItem(7);
    expect(r).toEqual({ ok: false, error: "That file is no longer on this PC.", status: 410 });
  });
});

describe("openUrl", () => {
  it("sends the address as JSON", async () => {
    const spy = mockFetch(new Response(null, { status: 204 }));
    await openUrl("https://example.com/a?b=1");
    const [path, init] = spy.mock.calls[0] as [string, RequestInit];
    expect(path).toBe("/pc/api/open-url");
    expect(init.method).toBe("POST");
    expect(JSON.parse(init.body as string)).toEqual({ url: "https://example.com/a?b=1" });
  });
});

describe("fileExists", () => {
  it("reads the exists flag", async () => {
    mockFetch(new Response(JSON.stringify({ exists: false }), { status: 200 }));
    expect(await fileExists(9)).toBe(false);
  });

  it("is null when the server cannot say", async () => {
    mockFetch(new Response("", { status: 404 }));
    expect(await fileExists(9)).toBeNull();
    vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new Error("down")));
    expect(await fileExists(9)).toBeNull();
  });
});
