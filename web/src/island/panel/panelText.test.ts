import { describe, expect, it } from "vitest";
import { panelEmpty, selectedAside } from "./panelText";

describe("panelEmpty", () => {
  it("shows Nothing to show with Add your phone and Open Phones on an empty Everything", () => {
    expect(panelEmpty({ kind: "all" }, "", 0)).toEqual({
      bhai: "sleepy",
      heading: "Nothing to show",
      text: "What you copy or share appears here, and opens in full.",
      actions: [
        { id: "pair", label: "Add your phone", variant: "primary" },
        { id: "phones", label: "Open Phones", variant: "glass" },
      ],
    });
  });
  it("does not ask to add a phone when phones are paired", () => {
    expect(panelEmpty({ kind: "all" }, "", 2)).toEqual({
      bhai: "rest",
      heading: "Nothing to show",
      text: "Copy something on this PC, or share from a paired phone. It appears here.",
      actions: [{ id: "phones", label: "Open Phones", variant: "glass" }],
    });
  });
  it("leaves the next step to the Public banner when phones are blocked", () => {
    const r = panelEmpty({ kind: "all" }, "", 2, "all", true);
    expect(r.heading).toBe("Nothing to show");
    expect(r.actions).toEqual([]);
  });
  it("lets Bhai glance and offers Clear search when a search finds nothing", () => {
    const r = panelEmpty({ kind: "all" }, "invoice", 2);
    expect(r.bhai).toBe("glance");
    expect(r.heading).toBe('Nothing matches "invoice"');
    expect(r.actions).toEqual([{ id: "clear", label: "Clear search", variant: "primary" }]);
  });
  it("keeps one action for the other sections", () => {
    const r = panelEmpty({ kind: "pinned" }, "", 2);
    expect(r.bhai).toBe("rest");
    expect(r.actions).toEqual([{ id: "all", label: "Show everything", variant: "primary" }]);
  });
});

describe("panelEmpty with a kind chip on", () => {
  it("says the kind is empty and offers to show all kinds", () => {
    expect(panelEmpty({ kind: "all" }, "", 2, "links")).toEqual({
      bhai: "glance",
      heading: "Nothing of this type",
      text: "Choose All to see everything.",
      actions: [{ id: "clear", label: "Show everything", variant: "primary" }],
    });
  });
});

describe("selectedAside", () => {
  it("says how many are selected and where the actions are", () => {
    expect(selectedAside(3)).toEqual({
      title: "3 selected",
      text: "Use the toolbar above to pin them, add them to a board or delete them.",
    });
  });
});
