import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Confirm } from "./Confirm";

const html = (el: React.ReactElement) => renderToStaticMarkup(el);
const noop = () => {};

const sample = (
  <Confirm
    question="Delete beach.jpg?"
    detail="Removes it from history only. Files stay where they are on this PC."
    safeLabel="Keep it"
    riskyLabel="Yes, delete"
    onSafe={noop}
    onRisky={noop}
  />
);

describe("Confirm", () => {
  it("is an alertdialog named by its question and described by its detail", () => {
    const out = html(sample);
    expect(out).toContain('role="alertdialog"');
    expect(out).toContain('data-ui="confirm"');
    const labelled = out.match(/aria-labelledby="([^"]+)"/)?.[1];
    const described = out.match(/aria-describedby="([^"]+)"/)?.[1];
    expect(labelled).toBeTruthy();
    expect(described).toBeTruthy();
    expect(out).toContain(`id="${labelled}"`);
    expect(out).toContain(`id="${described}"`);
    expect(out).toMatch(/<h3[^>]*>Delete beach\.jpg\?<\/h3>/);
    expect(out).toMatch(/<p[^>]*>Removes it from history only\. Files stay where they are on this PC\.<\/p>/);
  });

  it("puts the safe button first and the risky one second", () => {
    const out = html(sample);
    const safe = out.indexOf("Keep it");
    const risky = out.indexOf("Yes, delete");
    expect(safe).toBeGreaterThan(-1);
    expect(risky).toBeGreaterThan(safe);
  });

  it("draws the safe button as compact glass and the risky one as compact solid danger", () => {
    const buttons = [...html(sample).matchAll(/<button[^>]*>/g)].map((m) => m[0]);
    expect(buttons).toHaveLength(2);
    expect(buttons[0]).toContain('data-variant="glass"');
    expect(buttons[0]).toContain('data-size="compact"');
    expect(buttons[0]).toContain('data-safe="true"');
    expect(buttons[1]).toContain('data-variant="danger-solid"');
    expect(buttons[1]).toContain('data-size="compact"');
    expect(buttons[1]).not.toContain("data-safe");
  });
});
