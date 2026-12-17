import { describe, expect, it } from "vitest";
import baseCss from "./base.css?raw";
import fontsCss from "./fonts.css?raw";
import tokensCss from "./tokens.css?raw";

const files: Record<string, string> = { "./fonts.css": fontsCss, "./base.css": baseCss, "./tokens.css": tokensCss };
const read = (name: string) => files[name];

describe("bundled fonts", () => {
  it("imports exactly Outfit 400, 500, 600 and JetBrains Mono 400, 600, latin only", () => {
    const imports = [...read("./fonts.css").matchAll(/@import\s+"([^"]+)"/g)].map((m) => m[1]);
    expect(imports).toEqual([
      "@fontsource/outfit/latin-400.css",
      "@fontsource/outfit/latin-500.css",
      "@fontsource/outfit/latin-600.css",
      "@fontsource/jetbrains-mono/latin-400.css",
      "@fontsource/jetbrains-mono/latin-600.css",
    ]);
  });

  it("loads from the bundle, never from a remote host", () => {
    expect(read("./fonts.css")).not.toMatch(/https?:|\/\//);
    expect(read("./base.css")).not.toMatch(/https?:/);
  });

  it("is imported by the base layer", () => {
    expect(read("./base.css")).toMatch(/^@import "\.\/fonts\.css";/);
  });

  it("names Outfit and JetBrains Mono first in the font tokens", () => {
    const tokens = read("./tokens.css");
    expect(tokens).toMatch(/--sb-font:\s*"Outfit",/);
    expect(tokens).toMatch(/--sb-mono:\s*"JetBrains Mono",/);
  });
});
