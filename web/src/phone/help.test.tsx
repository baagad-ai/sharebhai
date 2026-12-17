import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { FindCode, qrCells } from "./help";

describe("FindCode", () => {
  it("is a closed details card with the question as its summary", () => {
    const html = renderToStaticMarkup(<FindCode />);
    expect(html).toContain("<details");
    expect(html).not.toContain(" open");
    expect(html).toContain("How do I find the code?");
  });

  it("holds the three steps", () => {
    const html = renderToStaticMarkup(<FindCode />);
    expect(html).toContain("click the sharebhai capsule at the top of the screen");
    expect(html).toContain("Choose Add a phone.");
    expect(html).toContain("camera app");
  });
});

describe("qrCells", () => {
  const cells = qrCells();
  it("stays inside the 25 by 25 grid, with no cell twice", () => {
    expect(new Set(cells.map(([x, y]) => `${x},${y}`)).size).toBe(cells.length);
    for (const [x, y] of cells) {
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThan(25);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y).toBeLessThan(25);
    }
  });
  it("leaves the three finder corners and the centre free", () => {
    for (const [x, y] of cells) {
      expect(x < 8 && y < 8).toBe(false);
      expect(x > 16 && y < 8).toBe(false);
      expect(x < 8 && y > 16).toBe(false);
      expect(x >= 10 && x <= 14 && y >= 10 && y <= 14).toBe(false);
    }
  });
  it("fills about half of the free cells and changes with the seed", () => {
    expect(cells.length).toBeGreaterThan(150);
    expect(cells.length).toBeLessThan(260);
    expect(qrCells(8)).not.toEqual(cells);
  });
});
