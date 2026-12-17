import { describe, expect, it } from "vitest";
import tokens from "./tokens.css?raw";
import buttonCss from "./Button/Button.module.css?raw";

const token = (name: string) => {
  const m = new RegExp(`${name}:\\s*([^;]+);`).exec(tokens);
  if (!m) throw new Error(`${name} is missing from tokens.css`);
  return m[1].trim();
};
const alphas = (value: string) => [...value.matchAll(/rgba\([^)]*,\s*([\d.]+)\)/g)].map((m) => Number(m[1]));

describe("glow and sheen", () => {
  it("keeps the primary button free of glow at rest", () => {
    expect(token("--sb-primary-shadow")).not.toContain("--sb-electric-glow");
  });
  it("lets the primary button glow only while it is hovered, focused or pressed", () => {
    expect(buttonCss).toMatch(/data-variant="primary"\][^{]*:hover[^{]*\{[^}]*--sb-primary-shadow-active/);
    expect(token("--sb-primary-shadow-active")).toContain("--sb-electric-glow");
  });
  it("keeps the sheen and the glows light", () => {
    expect(Number(token("--sb-sheen-opacity"))).toBeLessThanOrEqual(0.08);
    expect(Math.max(...alphas(token("--sb-sheen")))).toBeLessThanOrEqual(0.35);
    expect(Math.max(...alphas(token("--sb-electric-glow")))).toBeLessThanOrEqual(0.4);
    for (const face of ["--sb-face-glow", "--sb-face-glow-ok", "--sb-face-glow-bad"]) {
      expect(Math.max(...alphas(token(face)))).toBeLessThanOrEqual(0.6);
    }
  });
});
