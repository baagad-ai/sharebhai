import { describe, expect, it } from "vitest";
import scrollbarCss from "./scrollbar.css?raw";
import islandStyles from "../island/styles.css?raw";

const modules = import.meta.glob("../{island,ui}/**/*.module.css", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

describe("scrollbars", () => {
  it("hide the arrow buttons and draw a thin token thumb", () => {
    expect(scrollbarCss).toMatch(/::-webkit-scrollbar-button\s*\{[^}]*display:\s*none/);
    expect(scrollbarCss).toMatch(/::-webkit-scrollbar-thumb\s*\{[^}]*var\(--sb-/);
  });

  it("load in the island", () => {
    expect(islandStyles).toContain('@import "../ui/scrollbar.css"');
  });

  it("are not switched off by a standard scrollbar property in a component", () => {
    const offenders = Object.entries(modules)
      .filter(([, css]) => /scrollbar-(width|color)/.test(css))
      .map(([file]) => file);
    expect(offenders, "scrollbar-width and scrollbar-color turn off the styled thumb that hides the arrow buttons").toEqual([]);
  });
});
