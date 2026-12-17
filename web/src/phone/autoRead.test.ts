import { describe, expect, it } from "vitest";
import { autoReadAvailable, shouldSend } from "./autoRead";

const ANDROID = "Mozilla/5.0 (Linux; Android 15; Pixel 8) AppleWebKit/537.36 Chrome/131.0 Mobile Safari/537.36";
const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile/15E148 Safari/604.1";

describe("autoReadAvailable", () => {
  it("needs Android, the secure address and a readable clipboard", () => {
    expect(autoReadAvailable(ANDROID, true, true)).toBe(true);
    expect(autoReadAvailable(ANDROID, false, true)).toBe(false);
    expect(autoReadAvailable(ANDROID, true, false)).toBe(false);
  });

  it("is never offered on an iPhone, which asks on every read", () => {
    expect(autoReadAvailable(IPHONE, true, true)).toBe(false);
  });
});

describe("shouldSend", () => {
  const none = new Set<string>();
  it("sends new text once", () => {
    expect(shouldSend("hello", "h1", null, none)).toBe(true);
    expect(shouldSend("hello", "h1", "h1", none)).toBe(false);
  });

  it("skips blank text", () => {
    expect(shouldSend("  \n", "h2", null, none)).toBe(false);
  });

  it("does not send back what just came from the PC", () => {
    expect(shouldSend("from pc", "h3", null, new Set(["h3"]))).toBe(false);
  });
});
