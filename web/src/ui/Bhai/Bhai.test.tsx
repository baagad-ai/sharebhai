import baseCss from "../base.css?raw";
import bhaiCss from "./Bhai.module.css?raw";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { BHAI_STATES } from "../bhai";
import { Bhai } from "./Bhai";

const html = (el: React.ReactElement) => renderToStaticMarkup(el);

describe("Bhai", () => {
  it("is decorative without a label", () => {
    const out = html(<Bhai state="rest" size={36} />);
    expect(out).toContain('aria-hidden="true"');
    expect(out).not.toContain("role=");
    expect(out).not.toContain("aria-label");
  });

  it("names itself 'Bhai, <State>' when it has a label", () => {
    const out = html(<Bhai state="worried" size={36} label="Worried" />);
    expect(out).toContain('role="img"');
    expect(out).toContain('aria-label="Bhai, Worried"');
    expect(out).not.toContain("aria-hidden");
  });

  it("draws on the 36 by 21 face grid and scales the height with the width", () => {
    const out = html(<Bhai state="rest" size={72} />);
    expect(out).toContain('viewBox="0 0 36 21"');
    expect(out).toContain('width="72"');
    expect(out).toContain('height="42"');
    expect(html(<Bhai state="rest" size={46} />)).toContain('height="26.8"');
  });

  it("marks the active state and carries every face for the crossfade", () => {
    const out = html(<Bhai state="happy" size={36} />);
    expect(out).toContain('data-state="happy"');
    for (const state of BHAI_STATES) expect(out).toContain(`data-face="${state}"`);
    expect(out.match(/data-active="true"/g)).toHaveLength(1);
  });

  it("maps each state to its glow", () => {
    expect(html(<Bhai state="rest" size={36} />)).toContain('data-glow="electric"');
    expect(html(<Bhai state="happy" size={36} />)).toContain('data-glow="ok"');
    expect(html(<Bhai state="wink" size={36} />)).toContain('data-glow="ok"');
    expect(html(<Bhai state="worried" size={36} />)).toContain('data-glow="bad"');
    expect(html(<Bhai state="sleepy" size={36} />)).toContain('data-glow="dim"');
  });

  it("uses theme tokens through classes, never a hard-coded colour", () => {
    const out = html(<Bhai state="surprised" size={36} />);
    expect(out).not.toMatch(/#[0-9a-f]{3,6}/i);
    expect(out).not.toContain("data:");
  });
});

describe("Bhai under reduced motion", () => {
  it("is exempt from the base rule that removes every transition, so states still crossfade", () => {
    expect(baseCss).toContain('[data-ui="bhai"]');
  });

  it("animates only opacity and transform", () => {
    const transitions = [...bhaiCss.matchAll(/transition:\s*([^;]+);/g)].flatMap((m) =>
      [...m[1].matchAll(/(^|,)\s*([a-z-]+)\s/g)].map((t) => t[2]),
    );
    expect(transitions.length).toBeGreaterThan(0);
    for (const prop of transitions) expect(["opacity", "transform"]).toContain(prop);
  });
});
