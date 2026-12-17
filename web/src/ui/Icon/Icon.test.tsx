import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ICON_NAMES, Icon } from "./Icon";

const html = (el: React.ReactElement) => renderToStaticMarkup(el);

describe("Icon", () => {
  it("ships every name of the brand kit", () => {
    expect(ICON_NAMES).toHaveLength(45);
    for (const name of ["copy", "link", "trash", "qr", "hand", "shield", "pc", "board", "more"]) {
      expect(ICON_NAMES).toContain(name);
    }
  });

  it.each(ICON_NAMES)("%s draws at least one shape", (name) => {
    const out = html(<Icon name={name} />);
    expect(out).toMatch(/<(path|rect|circle) /);
  });

  it("draws on a 24 grid at 20 px by default", () => {
    const out = html(<Icon name="copy" />);
    expect(out).toContain('viewBox="0 0 24 24"');
    expect(out).toContain('width="20"');
    expect(out).toContain('height="20"');
    expect(out).toContain('fill="none"');
    expect(out).toContain('data-ui="icon"');
  });

  it("accepts 16, 20 and 24", () => {
    for (const size of [16, 20, 24] as const) {
      expect(html(<Icon name="check" size={size} />)).toContain(`width="${size}"`);
    }
  });

  it("is hidden from assistive tech unless it has a label", () => {
    expect(html(<Icon name="check" />)).toContain('aria-hidden="true"');
    const out = html(<Icon name="check" label="Done" />);
    expect(out).toContain('role="img"');
    expect(out).toContain('aria-label="Done"');
    expect(out).not.toContain("aria-hidden");
  });

  it("uses the stroke and join styles from the module, not inline colours", () => {
    const out = html(<Icon name="copy" />);
    expect(out).not.toMatch(/#[0-9a-f]{3,6}/i);
  });
});
