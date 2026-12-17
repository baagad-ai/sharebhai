import { afterEach, describe, expect, it, vi } from "vitest";
import { updateSettings } from "./api";

afterEach(() => vi.unstubAllGlobals());

describe("updateSettings", () => {
  it("carries the Bhai settings in the body", async () => {
    const spy = vi.fn().mockResolvedValue(new Response("{}", { status: 200 }));
    vi.stubGlobal("fetch", spy);
    await updateSettings({
      showBhai: false,
      bhaiEnergy: "still",
      rotatingLine: { today: true },
      lastWinkAt: 5,
      lastTipAt: 6,
    });
    const init = spy.mock.calls[0][1] as RequestInit;
    expect(JSON.parse(init.body as string)).toEqual({
      showBhai: false,
      bhaiEnergy: "still",
      rotatingLine: { today: true },
      lastWinkAt: 5,
      lastTipAt: 6,
    });
  });
});
