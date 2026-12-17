import { describe, expect, it } from "vitest";
import { stripEmpty } from "./stripEmpty";

const base = { tab: "recent" as const, query: "", searching: false, deviceCount: 1, filter: "all" as const };

describe("stripEmpty", () => {
  it("is Sleepy with Add your phone when no phone is paired", () => {
    expect(stripEmpty({ ...base, deviceCount: 0 })).toEqual({
      face: "sleepy",
      heading: "Pair a phone to start sending",
      text: "Scan a code with its camera. It takes a minute.",
      action: "pair",
      actionLabel: "Add your phone",
    });
  });
  it("is Rest when phones are paired and nothing was shared", () => {
    expect(stripEmpty(base)).toEqual({
      face: "rest",
      heading: "Nothing shared yet",
      text: "Copy something on this PC, or send text from a paired phone.",
      action: null,
      actionLabel: "",
    });
  });
  it("is Glance with Clear search when a search matches nothing", () => {
    expect(stripEmpty({ ...base, query: " invoice march " })).toEqual({
      face: "glance",
      heading: 'Nothing matches "invoice march"',
      text: "Try fewer words.",
      action: "clear",
      actionLabel: "Clear search",
    });
  });
  it("is Rest on an empty Pinned tab, and says how to pin", () => {
    expect(stripEmpty({ ...base, tab: "pinned" })).toEqual({
      face: "rest",
      heading: "Nothing pinned yet",
      text: "Use More on a card to pin it.",
      action: null,
      actionLabel: "",
    });
  });
  it("puts a search ahead of an unpaired state or the Pinned tab", () => {
    expect(stripEmpty({ ...base, deviceCount: 0, query: "x" }).action).toBe("clear");
    expect(stripEmpty({ ...base, tab: "pinned", query: "x" }).action).toBe("clear");
  });
  it("shows a Searching line while the server answers", () => {
    expect(stripEmpty({ ...base, query: "x", searching: true })).toMatchObject({ face: "rest", heading: "Searching", action: null });
  });
  it("says what the kind filter hides, and offers Show all", () => {
    expect(stripEmpty({ ...base, filter: "files" })).toEqual({
      face: "rest",
      heading: "No files yet",
      text: "Show all to see everything.",
      action: "all",
      actionLabel: "Show all",
    });
    expect(stripEmpty({ ...base, filter: "media" }).heading).toBe("No photos or videos yet");
    expect(stripEmpty({ ...base, filter: "media", tab: "pinned" }).heading).toBe("No photos or videos pinned yet");
    expect(stripEmpty({ ...base, filter: "files", deviceCount: 0 }).heading).toBe("No files yet");
  });
  it("lets a search win over the filter", () => {
    expect(stripEmpty({ ...base, filter: "files", query: "x" }).action).toBe("clear");
  });
  it("ignores the unpaired state on the Pinned tab", () => {
    expect(stripEmpty({ ...base, tab: "pinned", deviceCount: 0 }).heading).toBe("Nothing pinned yet");
  });
});
