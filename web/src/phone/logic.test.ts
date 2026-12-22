import { describe, expect, it } from "vitest";
import type { FeedItem } from "../shared/feed";
import { canRetryUpload, displayLink, filterItems, extLabel, headerFace, highlight, hintOnce, holdsPairView, isBooting, itemKind, noMatches, olderLabel, REVEAL_FIRST, REVEAL_STEP, revealFocusTarget, revealLimit, revealMore, pairReason, secureAskOpens, slowConnect } from "./logic";

const text = (id: number, t: string): FeedItem => ({ id, direction: "pc->phone", kind: "text", text: t, createdAt: id });
const file = (id: number, name: string, mime: string): FeedItem => ({
  id,
  direction: "phone->pc",
  kind: "file",
  text: name,
  createdAt: id,
  file: { name, size: 10, mime, state: "done", thumb: false },
});

describe("displayLink", () => {
  it("shows the path and query readable", () => {
    expect(displayLink("https://www.openstreetmap.org/search?query=Indiranagar%20Metro%20Station")).toEqual({
      host: "openstreetmap.org",
      path: "/search?query=Indiranagar Metro Station",
    });
  });
  it("leaves broken escapes alone and hides a bare slash", () => {
    expect(displayLink("https://a.test/50%off").path).toBe("/50%off");
    expect(displayLink("https://a.test/").path).toBe("");
  });
});

describe("hintOnce", () => {
  const store = () => {
    const m = new Map<string, string>();
    return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
  };
  it("shows the first time on plain HTTP and never again", () => {
    const s = store();
    expect(hintOnce(s, false)).toBe(true);
    expect(hintOnce(s, false)).toBe(false);
  });
  it("never shows on a secured page and does not use up the hint", () => {
    const s = store();
    expect(hintOnce(s, true)).toBe(false);
    expect(hintOnce(s, false)).toBe(true);
  });
});

describe("pairReason", () => {
  it("tells denied, expired and unreachable apart", () => {
    expect(pairReason("The PC owner said no. Scan the code again to retry.").kind).toBe("denied");
    expect(pairReason("The request expired. Scan the code again.").kind).toBe("expired");
    expect(pairReason("That request is gone. Scan the code again.").kind).toBe("expired");
    expect(pairReason("Could not reach your PC. Check that both are on the same Wi-Fi, then scan again.").kind).toBe("unreachable");
    expect(pairReason(undefined)).toEqual({ kind: "scan" });
  });
});

describe("filterItems", () => {
  const items = [
    text(1, "Gate code 4471"),
    text(2, "https://www.openstreetmap.org/search?query=Indiranagar%20Metro%20Station"),
    file(3, "beach.jpg", "image/jpeg"),
    file(4, "Quarterly report.pdf", "application/pdf"),
  ];
  it("classifies items", () => {
    expect(items.map(itemKind)).toEqual(["text", "link", "photo", "file"]);
  });
  it("searches text, decoded links and file names", () => {
    expect(filterItems(items, "metro station", "all").map((i) => i.id)).toEqual([2]);
    expect(filterItems(items, "report", "all").map((i) => i.id)).toEqual([4]);
  });
  it("filters by kind", () => {
    expect(filterItems(items, "", "photo").map((i) => i.id)).toEqual([3]);
    expect(filterItems(items, "", "file").map((i) => i.id)).toEqual([3, 4]);
  });
});

describe("canRetryUpload", () => {
  it("never retries a failure the phone found before sending", () => {
    expect(canRetryUpload({ kind: "local" })).toBe(false);
  });
  it("never retries when the PC says the file is too large or the phone is not allowed", () => {
    expect(canRetryUpload({ kind: "http", status: 413 })).toBe(false);
    expect(canRetryUpload({ kind: "http", status: 401 })).toBe(false);
    expect(canRetryUpload({ kind: "http", status: 403 })).toBe(false);
  });
  it("retries interrupted uploads and PC-side faults that can clear", () => {
    expect(canRetryUpload({ kind: "network" })).toBe(true);
    expect(canRetryUpload({ kind: "http", status: 400 })).toBe(true);
    expect(canRetryUpload({ kind: "http", status: 507 })).toBe(true);
  });
});

describe("slowConnect", () => {
  it("is null before 8 seconds", () => {
    expect(slowConnect(0)).toBeNull();
    expect(slowConnect(7999)).toBeNull();
  });
  it("gives the warn notice copy from 8 seconds on", () => {
    expect(slowConnect(8000)).toEqual({ title: "Taking longer than usual", body: "Check this phone is on the same Wi-Fi as your PC." });
    expect(slowConnect(60000)).not.toBeNull();
  });
});

describe("noMatches", () => {
  it("quotes what was searched", () => {
    expect(noMatches("invoce", 12)).toEqual({ title: 'Nothing matches "invoce"', action: "Clear search" });
    expect(noMatches("  invoce ", 3).title).toBe('Nothing matches "invoce"');
  });
  it("says there is nothing to search when the history is empty", () => {
    expect(noMatches("", 0)).toEqual({ title: "Nothing to search yet", extra: "Send a text or a file, then search it here.", action: "Close search" });
    expect(noMatches("abc", 0).action).toBe("Close search");
  });
  it("names the filter next action when only a kind filter hides everything", () => {
    expect(noMatches("", 5)).toEqual({ title: "Nothing in this filter", action: "Clear search" });
  });
});

describe("headerFace", () => {
  const base = { away: false, sending: false, empty: false };
  it("is worried when the PC is out of reach, busy while sending, wink on the first empty home, else rest", () => {
    expect(headerFace({ ...base, away: true, sending: true })).toBe("worried");
    expect(headerFace({ ...base, sending: true })).toBe("busy");
    expect(headerFace({ ...base, empty: true })).toBe("wink");
    expect(headerFace(base)).toBe("rest");
  });
});

describe("extLabel", () => {
  it("shows the extension in capitals, short", () => {
    expect(extLabel("report-march.pdf")).toBe("PDF");
    expect(extLabel("archive.tar.gz")).toBe("GZ");
    expect(extLabel("holiday.mov")).toBe("MOV");
    expect(extLabel("verylongextension.abcdefgh")).toBe("ABCD");
  });
  it("is empty when there is no extension", () => {
    expect(extLabel("README")).toBe("");
    expect(extLabel(".env")).toBe("");
    expect(extLabel("trailing.")).toBe("");
  });
});

describe("highlight", () => {
  it("splits text around every match, ignoring case", () => {
    expect(highlight("The Invoice for March: invoice", "invoice")).toEqual([
      { text: "The ", hit: false },
      { text: "Invoice", hit: true },
      { text: " for March: ", hit: false },
      { text: "invoice", hit: true },
    ]);
  });
  it("returns one plain piece for an empty query or no match, and treats the query as plain text", () => {
    expect(highlight("abc", "")).toEqual([{ text: "abc", hit: false }]);
    expect(highlight("abc", "x")).toEqual([{ text: "abc", hit: false }]);
    expect(highlight("a.c abc", ".")).toEqual([
      { text: "a", hit: false },
      { text: ".", hit: true },
      { text: "c abc", hit: false },
    ]);
  });
});

describe("the PC asking this phone to secure", () => {
  it("opens the secure steps, or the sheet that says why it cannot, and nothing once secured", () => {
    expect(secureAskOpens({ secure: false, hasInfo: true })).toBe("flow");
    expect(secureAskOpens({ secure: false, hasInfo: false })).toBe("sheet");
    expect(secureAskOpens({ secure: true, hasInfo: true })).toBe(null);
  });
});

describe("holdsPairView", () => {
  it("holds the pairing screen back for a phone that already has a session while it connects", () => {
    expect(holdsPairView(true, "scan")).toBe(true);
    expect(holdsPairView(true, "connecting")).toBe(true);
    expect(holdsPairView(true, "requesting")).toBe(true);
  });
  it("shows it at once to a phone with no session", () => {
    expect(holdsPairView(false, "scan")).toBe(false);
  });
  it("never holds back a code, a connected page or a reconnect", () => {
    expect(holdsPairView(true, "waiting")).toBe(false);
    expect(holdsPairView(true, "connected")).toBe(false);
    expect(holdsPairView(true, "reconnecting")).toBe(false);
  });
});

describe("progressive reveal", () => {
  it("starts with a small first batch for a fresh list or a new search", () => {
    expect(revealLimit({ scope: "all|", limit: 96 }, "all|")).toBe(96);
    expect(revealLimit({ scope: "all|", limit: 96 }, "all|cat")).toBe(REVEAL_FIRST);
  });
  it("grows by one batch from the current limit", () => {
    expect(revealMore({ scope: "a", limit: REVEAL_FIRST }, "a")).toEqual({ scope: "a", limit: REVEAL_FIRST + REVEAL_STEP });
  });
  it("starts over from the first batch when the scope changed", () => {
    expect(revealMore({ scope: "old", limit: 200 }, "new")).toEqual({ scope: "new", limit: REVEAL_FIRST + REVEAL_STEP });
  });
  it("names the button by how many older items it adds", () => {
    expect(olderLabel(1)).toBe("Show 1 older item");
    expect(olderLabel(5)).toBe("Show 5 older items");
    expect(olderLabel(1976)).toBe(`Show ${REVEAL_STEP} older items`);
  });
});

describe("revealFocusTarget", () => {
  it("points at the first card the reveal adds, so focus does not fall to the page when the button goes", () => {
    expect(revealFocusTarget([9, 8, 7, 6], 2)).toBe(7);
  });
  it("has no target when nothing is hidden", () => {
    expect(revealFocusTarget([9, 8], 2)).toBeNull();
  });
});

describe("isBooting", () => {
  it("is true until the socket is ready, so the home shell shows a connecting state", () => {
    expect(isBooting("scan")).toBe(true);
    expect(isBooting("connecting")).toBe(true);
    expect(isBooting("requesting")).toBe(true);
  });
  it("is false once connected or reconnecting", () => {
    expect(isBooting("connected")).toBe(false);
    expect(isBooting("reconnecting")).toBe(false);
  });
});
