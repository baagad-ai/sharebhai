import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { ICON_SHAPES, type Shape } from "../ui/Icon/shapes";
import { Glyph, singlePath } from "./glyph";

describe("Glyph", () => {
  it("draws every shape of an icon with one path element", () => {
    const html = renderToStaticMarkup(<Glyph name="phone" size={16} />);
    expect(html.match(/<path/g)).toHaveLength(1);
    expect(html).toContain('aria-hidden="true"');
    expect(html).toContain('width="16"');
  });

  it("keeps one subpath per source shape so nothing is lost in the merge", () => {
    for (const [name, shapes] of Object.entries(ICON_SHAPES)) {
      const subpaths = (singlePath(shapes as readonly Shape[]).match(/M/g) ?? []).length;
      const sources = (shapes as readonly Shape[]).reduce((n, s) => n + (s.t === "path" ? (s.d.match(/M/g) ?? []).length : 1), 0);
      expect(subpaths, name).toBe(sources);
    }
  });

  it("turns a rounded rect into a closed path with four arcs", () => {
    const d = singlePath([{ t: "rect", x: 7, y: 2.5, w: 10, h: 19, r: 2.5 }]);
    expect(d.startsWith("M9.5 2.5H14.5")).toBe(true);
    expect(d.match(/A/g)).toHaveLength(4);
    expect(d.endsWith("Z")).toBe(true);
  });
});
