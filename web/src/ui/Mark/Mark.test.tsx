import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import markCss from "./Mark.module.css?raw";
import { Mark, Wordmark } from "./Mark";
import { markMaster } from "./master";

const html = (el: React.ReactElement) => renderToStaticMarkup(el);

describe("markMaster", () => {
  it("picks the hand-tuned master at or below the size", () => {
    expect(markMaster(16)).toBe(16);
    expect(markMaster(18)).toBe(16);
    expect(markMaster(20)).toBe(20);
    expect(markMaster(24)).toBe(24);
    expect(markMaster(28)).toBe(24);
    expect(markMaster(30)).toBe(30);
    expect(markMaster(32)).toBe(32);
    expect(markMaster(36)).toBe(36);
    expect(markMaster(40)).toBe(40);
    expect(markMaster(47)).toBe(40);
  });

  it("uses the 48 master only from 48 up, so it is never scaled below 48", () => {
    expect(markMaster(48)).toBe("master");
    expect(markMaster(96)).toBe("master");
    for (let size = 1; size < 48; size++) expect(markMaster(size)).not.toBe("master");
  });

  it("falls back to the 16 master for tiny sizes", () => {
    expect(markMaster(12)).toBe(16);
  });
});

describe("Mark", () => {
  it("is decorative unless it has a label", () => {
    expect(html(<Mark size={32} />)).toContain('aria-hidden="true"');
    const out = html(<Mark size={32} label="sharebhai" />);
    expect(out).toContain('role="img"');
    expect(out).toContain('aria-label="sharebhai"');
  });

  it("renders at the requested size on the chosen master's grid", () => {
    const out = html(<Mark size={12} />);
    expect(out).toContain('width="12"');
    expect(out).toContain('height="12"');
    expect(out).toContain('viewBox="0 0 16 16"');
    expect(html(<Mark size={30} />)).toContain('viewBox="0 0 30 30"');
    expect(html(<Mark size={64} />)).toContain('viewBox="0 0 48 48"');
  });

  it("is solid from 16 to 24, lifted from 30 and has catchlights from 36", () => {
    expect(html(<Mark size={24} />)).not.toContain('data-part="lift"');
    expect(html(<Mark size={30} />)).toContain('data-part="lift"');
    expect(html(<Mark size={32} />)).not.toContain('data-part="light"');
    expect(html(<Mark size={36} />)).toContain('data-part="light"');
    expect(html(<Mark size={40} />).match(/data-part="light"/g)).toHaveLength(2);
  });

  it("gives every instance its own gradient ids so two sizes never share one", () => {
    const out = html(
      <>
        <Mark size={16} />
        <Mark size={20} />
      </>,
    );
    const ids = [...out.matchAll(/<linearGradient id="([^"]+)"/g)].map((m) => m[1]);
    expect(ids.length).toBeGreaterThan(1);
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("takes its colours from tokens, with no hex, rgb or data: URI", () => {
    for (const size of [16, 30, 36, 48]) {
      const out = html(<Mark size={size} />);
      expect(out).not.toMatch(/#[0-9a-f]{3,8}\b/i);
      expect(out).not.toMatch(/rgba?\(/);
      expect(out).not.toContain("data:");
    }
    expect(markCss).toContain("--sb-mark-top");
    expect(markCss).toContain("--sb-mark-bottom");
    expect(markCss).toContain("--sb-face");
    expect(markCss).toContain("--sb-eye");
  });
});

describe("Wordmark", () => {
  it("draws the outlined wordmark in the current text colour", () => {
    const out = html(<Wordmark height={20} />);
    expect(out).toContain('viewBox="1 27 443 75"');
    expect(out).toContain('fill="currentColor"');
    expect(out).toContain('height="20"');
    expect(out).toContain('aria-hidden="true"');
  });

  it("can name itself", () => {
    const out = html(<Wordmark height={20} label="sharebhai" />);
    expect(out).toContain('aria-label="sharebhai"');
    expect(out).toContain('role="img"');
  });
});
