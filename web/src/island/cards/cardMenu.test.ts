import { describe, expect, it } from "vitest";
import type { FeedItem } from "../../shared/feed";
import type { Transfer } from "../../shared/size";
import { cardMenuRows, sendTargets } from "./cardMenu";

const text: FeedItem = { id: 1, direction: "phone->pc", kind: "text", text: "hello", createdAt: 1 };
const file = (state: string, over: Partial<FeedItem> = {}): FeedItem => ({
  id: 2,
  direction: "phone->pc",
  kind: "file",
  text: "beach.jpg",
  createdAt: 1,
  file: { name: "beach.jpg", size: 10, mime: "image/jpeg", state, thumb: true },
  ...over,
});

describe("cardMenuRows", () => {
  it("lists the finished file menu in canvas order, Delete last and in danger", () => {
    const rows = cardMenuRows(file("done"), {});
    expect(rows.map((r) => r.id)).toEqual(["reveal", "open", "send", "pin", "board", "delete"]);
    expect(rows.map((r) => r.label)).toEqual(["Show in folder", "Open", "Send to…", "Pin", "Add to board", "Delete"]);
    expect(rows.every((r) => !r.disabled)).toBe(true);
    expect(rows[5]).toMatchObject({ danger: true, separatorBefore: true });
    expect(rows[2].trailing).toBe("chev");
  });
  it("keeps the file actions but disables them, with the note, while the file is still arriving", () => {
    const live: Record<number, Transfer> = {
      2: { id: 2, deviceId: "d", direction: "phone->pc", name: "beach.jpg", size: 10, done: 3, state: "receiving" },
    };
    const rows = cardMenuRows(file("receiving"), live);
    expect(rows.slice(0, 3).map((r) => [r.id, r.disabled])).toEqual([
      ["reveal", true],
      ["open", true],
      ["send", true],
    ]);
    expect(rows[2].note).toBe("Open, Show in folder and Send to… work once the file has finished.");
    expect(rows[0].noteOf).toBe("send");
    expect(rows[1].noteOf).toBe("send");
    expect(rows[2].noteOf).toBeUndefined();
    expect(rows.find((r) => r.id === "delete")?.disabled).toBeFalsy();
    expect(rows.find((r) => r.id === "pin")?.disabled).toBeFalsy();
  });
  it("has no file rows on text", () => {
    expect(cardMenuRows(text, {}).map((r) => r.id)).toEqual(["pin", "board", "delete"]);
  });
  it("offers Unpin, Change board and Remove from the board", () => {
    const rows = cardMenuRows({ ...text, pinned: true, board: "Trip" }, {});
    expect(rows.map((r) => r.label)).toEqual(["Unpin", "Change board", "Remove from Trip", "Delete"]);
  });
});

describe("sendTargets", () => {
  const devices = [
    { id: "d1", name: "Pixel 8", connected: true },
    { id: "d2", name: "iPhone", connected: false },
  ];
  it("hints that an away phone waits, and says Ready only when asked", () => {
    expect(sendTargets(devices, false).map((t) => [t.id, t.sub])).toEqual([
      ["d1", undefined],
      ["d2", "waits"],
      ["all", undefined],
    ]);
    expect(sendTargets(devices, true).map((t) => t.sub)).toEqual(["Ready", "waits", undefined]);
  });
  it("offers All phones from two phones only, and nothing with no phone", () => {
    expect(sendTargets(devices.slice(0, 1), false).map((t) => t.id)).toEqual(["d1"]);
    expect(sendTargets([], false)).toEqual([]);
  });
  it("marks an away phone with the away tone", () => {
    expect(sendTargets(devices, false)[1].tone).toBe("away");
  });
});
