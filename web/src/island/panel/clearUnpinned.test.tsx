import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ClearUnpinned } from "./ClearUnpinned";

const render = (unpinned: number, pinned: number) =>
  renderToStaticMarkup(<ClearUnpinned counts={{ total: unpinned + pinned, unpinned, pinned, shelf: 0 }} />);

describe("ClearUnpinned", () => {
  it("says there is nothing to clear instead of showing a disabled button", () => {
    const html = render(0, 2);
    expect(html).toContain("Nothing to clear. Pinned items are never cleared.");
    expect(html).not.toContain("<button");
  });
  it("offers the button, without the nothing-to-clear line, when there is something to clear", () => {
    const html = render(3, 1);
    expect(html).toContain("Clear unpinned items");
    expect(html).not.toContain("Nothing to clear");
  });
});
