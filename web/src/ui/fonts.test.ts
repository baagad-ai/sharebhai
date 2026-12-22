import { describe, expect, it } from "vitest";
import baseCss from "./base.css?raw";
import fontsCss from "./fonts.css?raw";
import monoCss from "./fonts-mono.css?raw";
import phoneFontsCss from "../phone/fonts.css?raw";
import phoneStyles from "../phone/styles.css?raw";
import islandStyles from "../island/styles.css?raw";
import tokensCss from "./tokens.css?raw";

const faces = (css: string) => [...css.matchAll(/font-family:\s*"([^"]+)";[\s\S]*?font-weight:\s*([\d ]+);[\s\S]*?url\("([^"]+)"\)/g)].map((m) => [m[1], m[2], m[3].split("/").pop()]);

describe("bundled fonts", () => {
  it("declares Outfit 400, 500, 600 and JetBrains Mono 400, 600 for the island, latin only", () => {
    expect([...faces(fontsCss), ...faces(monoCss)]).toEqual([
      ["Outfit", "400", "outfit-latin-400-normal.woff2"],
      ["Outfit", "500", "outfit-latin-500-normal.woff2"],
      ["Outfit", "600", "outfit-latin-600-normal.woff2"],
      ["JetBrains Mono", "400", "jetbrains-mono-latin-400-normal.woff2"],
      ["JetBrains Mono", "600", "jetbrains-mono-latin-600-normal.woff2"],
    ]);
  });

  it("gives the phone one variable Outfit subset for 400 to 600, limited by unicode-range so other scripts use the system font", () => {
    expect(faces(phoneFontsCss)).toEqual([["Outfit", "400 600", "outfit-phone-subset.woff2"]]);
    expect(phoneFontsCss).toMatch(/unicode-range:\s*U\+0020-007E/);
    expect(phoneFontsCss).toMatch(/font-display:\s*swap/);
  });

  it("ships woff2 only, so no .woff fallback is emitted", () => {
    for (const css of [fontsCss, monoCss, phoneFontsCss]) {
      expect(css).not.toMatch(/\.woff[^2]|format\("woff"\)/);
      expect(css).not.toMatch(/@import/);
    }
  });

  it("loads from the bundle, never from a remote host", () => {
    for (const css of [fontsCss, monoCss, phoneFontsCss, baseCss]) expect(css).not.toMatch(/https?:|\/\//);
  });

  it("keeps the phone off the island's static Outfit files", () => {
    expect(phoneStyles).toMatch(/@import "\.\/fonts\.css"/);
    expect(phoneStyles).not.toMatch(/ui\/fonts\.css/);
    expect(islandStyles).toMatch(/@import "\.\.\/ui\/fonts\.css"/);
  });

  it("names Outfit and JetBrains Mono first in the font tokens", () => {
    expect(tokensCss).toMatch(/--sb-font:\s*"Outfit",/);
    expect(tokensCss).toMatch(/--sb-mono:\s*"JetBrains Mono",/);
  });
});
