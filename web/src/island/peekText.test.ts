import { describe, expect, it } from "vitest";
import type { FeedItem } from "../shared/feed";
import { REACTION_HOLD_MS } from "../ui/bhai";
import { COPIED_MS, PEEK_MS, middleEllipsis, noticePeek, peekAge, peekHeld, peekSub, peekTitle, savedTo, sizeProgress } from "./peekText";
import { reduce } from "./state";

const NOW = 1_800_000_000_000;
const text: FeedItem = {
  id: 1,
  direction: "phone->pc",
  kind: "text",
  text: "Meet at the east gate at 6.",
  createdAt: NOW - 4 * 60_000,
  fromDevice: "Pixel 8",
};

describe("timings", () => {
  it("auto-closes a peek after 4.8 s and shows Copied for 1.2 s", () => {
    expect(PEEK_MS).toBe(4800);
    expect(COPIED_MS).toBe(1200);
  });
});

describe("peek text", () => {
  it("titles by kind and phone", () => {
    expect(peekTitle(text)).toBe("Text from Pixel 8");
    expect(peekTitle({ ...text, text: "https://example.com/a" })).toBe("Link from Pixel 8");
    expect(peekTitle({ ...text, fromDevice: undefined })).toBe("Text from a phone");
  });
  it("says how long ago", () => {
    expect(peekAge(NOW - 4 * 60_000, NOW)).toBe("4 min ago");
    expect(peekAge(NOW - 5000, NOW)).toBe("now");
    expect(peekAge(NOW - 3 * 3_600_000, NOW)).toBe("3 h ago");
  });
  it("says it is on the clipboard only while that is true", () => {
    expect(peekSub(text, { toClipboard: true, copyFailed: false, now: NOW })).toBe("On your clipboard too");
    expect(peekSub(text, { toClipboard: false, copyFailed: false, now: NOW })).toBe("4 min ago");
    expect(peekSub(text, { toClipboard: true, copyFailed: true, now: NOW })).toBe("4 min ago");
  });
});

describe("size progress", () => {
  it("shows one decimal in the unit of the whole file", () => {
    expect(sizeProgress(2_100_000, 5_000_000)).toBe("2.1 of 5.0 MB");
    expect(sizeProgress(400, 5_000)).toBe("0.4 of 5.0 KB");
    expect(sizeProgress(0, 900)).toBe("0 of 900 B");
    expect(sizeProgress(1_500_000_000, 2_000_000_000)).toBe("1.5 of 2.0 GB");
  });
});

describe("notice peeks", () => {
  it("is busy while sending", () => {
    expect(noticePeek("Sending report.pdf to Pixel 8")).toEqual({ state: "busy", title: "Sending report.pdf to Pixel 8" });
    expect(noticePeek("Sending 2 files to Pixel 8. Folders were skipped.").state).toBe("busy");
  });
  it("is happy when files are kept on the shelf", () => {
    expect(noticePeek("Kept report.pdf on the shelf").state).toBe("happy");
  });
  it("explains a drop outside the targets", () => {
    expect(noticePeek("Drop onto a device or Keep on shelf")).toEqual({
      state: "glance",
      title: "Drop onto a device or Keep on shelf",
      sub: "The file was let go outside the targets.",
    });
  });
  it("is worried for everything that went wrong", () => {
    expect(noticePeek("Folders are skipped. Only files can be sent.").state).toBe("worried");
    expect(noticePeek("No phones yet. Add a phone first, then send again.").state).toBe("worried");
    expect(noticePeek("That phone is no longer paired. Pair it again, then send again.").state).toBe("worried");
  });
});

describe("Copied hold", () => {
  it("uses the Bhai reaction hold", () => {
    expect(COPIED_MS).toBe(REACTION_HOLD_MS);
    expect(COPIED_MS).toBe(1200);
  });
});

describe("peek hold", () => {
  it("is held while the pointer is on the peek or it has keyboard focus", () => {
    expect(peekHeld({ hover: false, focus: false })).toBe(false);
    expect(peekHeld({ hover: true, focus: false })).toBe(true);
    expect(peekHeld({ hover: false, focus: true })).toBe(true);
    expect(peekHeld({ hover: true, focus: true })).toBe(true);
  });
  it("keeps a peek open when the pointer leaves but focus stays", () => {
    const s = reduce({ mode: "peek", peek: { kind: "notice", id: 1, text: "x" }, held: false }, { t: "hold", held: peekHeld({ hover: false, focus: true }) });
    expect(reduce(s, { t: "peek-timeout" }).mode).toBe("peek");
  });
});

describe("saved to", () => {
  it("shows the last folder only", () => {
    expect(savedTo("C:\\Users\\Sam\\Downloads")).toBe("Downloads");
    expect(savedTo("C:\\Users\\Sam\\Downloads\\sharebhai")).toBe("Downloads\\sharebhai");
    expect(savedTo("D:\\Inbox")).toBe("Inbox");
  });
  it("drops everything up to the user folder, then keeps the last two segments", () => {
    expect(savedTo("D:\\Files\\Share\\Inbox")).toBe("Share\\Inbox");
    expect(savedTo("C:\\Users\\Sam\\Documents\\Work\\Inbox")).toBe("Work\\Inbox");
    expect(savedTo("C:\\Users\\Sam\\Documents")).toBe("Documents");
  });
  it("never shows the account name", () => {
    expect(savedTo("C:\\Users\\Sam")).toBe("your user folder");
    expect(savedTo("C:\\Users\\Sam\\")).toBe("your user folder");
    expect(savedTo("C:/Users/Sam")).toBe("your user folder");
    for (const dir of ["C:\\Users\\Sam\\Downloads", "C:\\Users\\Sam\\Downloads\\sharebhai", "C:\\Users\\Sam\\Desktop\\a\\b"]) {
      expect(savedTo(dir)).not.toContain("Sam");
    }
  });
  it("is empty for nothing", () => {
    expect(savedTo("")).toBe("");
  });
});

describe("middle ellipsis", () => {
  it("leaves short names alone", () => {
    expect(middleEllipsis("report.pdf", 30)).toBe("report.pdf");
  });
  it("keeps the start, the end and the extension", () => {
    const name = "Screenshot_2026-12-11_at_17.41.22_final_final_v3_really_long_name.jpg";
    const out = middleEllipsis(name, 32);
    expect(out.length).toBeLessThanOrEqual(32);
    expect(out.startsWith("Screenshot_2026")).toBe(true);
    expect(out.endsWith("name.jpg")).toBe(true);
    expect(out).toContain("…");
  });
  it("handles a name with no extension", () => {
    const out = middleEllipsis("a".repeat(60), 20);
    expect(out.length).toBe(20);
    expect(out).toContain("…");
  });
});
