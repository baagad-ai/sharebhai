import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { RevealMore } from "./RevealMore";

describe("RevealMore", () => {
  it("is a real button, so a keyboard or screen reader user can load older items without scrolling", () => {
    const html = renderToStaticMarkup(<RevealMore remaining={1976} onMore={() => undefined} />);
    expect(html).toContain("<button");
    expect(html).toContain("Show 12 older items");
  });
});
