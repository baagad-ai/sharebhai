import { describe, expect, it } from "vitest";
import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import { bulkDeleteCopy, cardActionsFor, copyStatus, deleteCopy } from "./cards";

const text: FeedItem = { id: 1, direction: "phone->pc", kind: "text", text: "hello", createdAt: 1 };
const file = (state: string): FeedItem => ({
  id: 2,
  direction: "phone->pc",
  kind: "file",
  text: "a.pdf",
  createdAt: 1,
  file: { name: "a.pdf", size: 10, mime: "application/pdf", state, thumb: false },
});
const transfer = (state: Transfer["state"]): Transfer => ({
  id: 2,
  deviceId: "d",
  direction: "phone->pc",
  name: "a.pdf",
  size: 10,
  done: 3,
  state,
});

describe("cardActionsFor", () => {
  it("offers Copy and More on text", () => {
    expect(cardActionsFor(text, {})).toEqual(["copy", "more"]);
  });
  it("offers Send to and Remove on a shelf file, and no More", () => {
    expect(cardActionsFor(file("shelf"), {})).toEqual(["send-to", "remove"]);
  });
  it("offers View and More on a finished file", () => {
    expect(cardActionsFor(file("done"), {})).toEqual(["view", "more"]);
  });
  it("offers Cancel and More while a file moves, from the live transfer", () => {
    expect(cardActionsFor(file("done"), { 2: transfer("receiving") })).toEqual(["cancel", "more"]);
    expect(cardActionsFor(file("sending"), {})).toEqual(["cancel", "more"]);
  });
  it("offers only More on a file that is not ready", () => {
    expect(cardActionsFor(file("offered"), {})).toEqual(["more"]);
  });
  it("offers Retry and More on a failed send from the PC, from the item or the live transfer", () => {
    const out = (state: string) => ({ ...file(state), direction: "pc->phone" as const });
    expect(cardActionsFor(out("failed"), {})).toEqual(["retry", "more"]);
    expect(cardActionsFor(out("done"), { 2: transfer("failed") })).toEqual(["retry", "more"]);
  });
  it("never offers Retry on a failed receive, because the server only retries sends from the PC", () => {
    expect(cardActionsFor(file("failed"), {})).toEqual(["more"]);
    expect(cardActionsFor(file("done"), { 2: transfer("failed") })).toEqual(["more"]);
  });
});

describe("copyStatus", () => {
  it("is empty until a copy fails", () => {
    expect(copyStatus("idle")).toBe("");
    expect(copyStatus("ok")).toBe("");
  });
  it("tells the person how to copy by hand when it fails", () => {
    expect(copyStatus("fail")).toBe("Could not copy. Select the text and press Ctrl+C.");
  });
});

describe("deleteCopy", () => {
  it("names the file and says files stay on the PC", () => {
    const copy = deleteCopy({ ...file("done"), file: { name: "beach.jpg", size: 10, mime: "image/jpeg", state: "done", thumb: true } });
    expect(copy).toEqual({
      question: "Delete beach.jpg?",
      detail: "Removes it from history only. Files stay where they are on this PC.",
      safeLabel: "Keep it",
      riskyLabel: "Yes, delete",
    });
  });

  it("does not claim a file for a text item", () => {
    const copy = deleteCopy(text);
    expect(copy.question).toBe("Delete this item?");
    expect(copy.detail).toBe("Removes it from history.");
    expect(copy.safeLabel).toBe("Keep it");
    expect(copy.riskyLabel).toBe("Yes, delete");
  });
});

describe("bulkDeleteCopy", () => {
  it("counts the items in the question and on the risky button", () => {
    expect(bulkDeleteCopy(3)).toEqual({
      question: "Delete 3 items from history?",
      detail: "Files stay on this PC.",
      safeLabel: "Keep",
      riskyLabel: "Yes, delete 3",
    });
  });
});
