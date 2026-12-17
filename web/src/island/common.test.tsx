import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { DeviceIcon, FileIcon } from "./common";

const html = (el: React.ReactElement) => renderToStaticMarkup(el);

describe("file and device icons", () => {
  it("draw the brand line icons, never the glass-era images", () => {
    const cases = [<FileIcon mime="image/png" />, <FileIcon mime="video/mp4" />, <FileIcon mime="application/pdf" />, <DeviceIcon />];
    for (const el of cases) {
      const out = html(el);
      expect(out).toContain('data-ui="icon"');
      expect(out).not.toContain("<img");
      expect(out).not.toContain("/ui/glass/");
    }
  });
  it("picks the icon from the file type", () => {
    expect(html(<FileIcon mime="image/png" />)).toBe(html(<FileIcon mime="image/jpeg" />));
    expect(html(<FileIcon mime="image/png" />)).not.toBe(html(<FileIcon mime="video/mp4" />));
    expect(html(<FileIcon mime="video/mp4" />)).not.toBe(html(<FileIcon mime="application/pdf" />));
  });
});
