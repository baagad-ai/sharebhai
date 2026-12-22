import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { capsuleView } from "../src/island/capsuleView";
import { stripView } from "../src/island/stripViews";

const NOW = 1_800_000_000_000;
const pixel = { id: "d1", name: "Pixel 8", connectedAt: 1, secure: false, connected: true };
const link = {
  id: 1,
  direction: "phone->pc",
  kind: "text",
  text: "https://instagram.com/p/C9xQ2",
  createdAt: NOW - 120_000,
  fromDevice: "Pixel 8",
};
const base = {
  loaded: true,
  live: true,
  sharingOn: true,
  devices: [pixel],
  showBhai: true,
  energy: "lively",
  reducedMotion: false,
  blink: false,
  moving: [],
  pendingNames: [],
  failed: null,
  reaction: null,
  glance: null,
  last: link,
  publicBlocked: false,
};

const cases = {
  rest: {},
  connecting: { loaded: false },
  phonesMany: { devices: [pixel, { ...pixel, id: "d3", name: "Galaxy Tab" }, { ...pixel, id: "d4", name: "Pixel 6" }] },
  noPhone: { devices: [] },
  pending: { pendingNames: ["Pixel 8"] },
  moving: { moving: [{ id: 1, deviceId: "d1", direction: "phone->pc", name: "report.pdf", size: 100, done: 42, state: "receiving" }] },
  failed: { failed: { text: "Couldn't send report.pdf", itemId: 5 } },
  publicBlocked: { publicBlocked: true },
  happy: { reaction: { state: "happy", text: "Sent to iPhone" } },
  plainIcon: { showBhai: false },
  glance: { glance: { text: "Photo from iPhone", em: "· now" } },
};

const here = path.dirname(fileURLToPath(import.meta.url));
const fixture = path.resolve(here, "../../crates/glass/tests/fixtures/rest-views.json");
const surfaces = Object.fromEntries(Object.entries(cases).map(([name, o]) => [name, { surface: "rest", view: capsuleView({ ...base, ...o }) }]));
const text = JSON.stringify(JSON.parse(JSON.stringify(surfaces)), null, 2) + "\n";

describe("the view model JSON the native side reads", () => {
  it("matches the Rust fixture, which a Rust test round-trips through serde", () => {
    if (process.env.UPDATE_VIEW_FIXTURE === "1") writeFileSync(fixture, text);
    expect(readFileSync(fixture, "utf8").replace(/\r\n/g, "\n")).toBe(text);
  });
  it("covers every lead kind and every right-hand slot", () => {
    const views = Object.values(surfaces).map((s) => s.view);
    expect(new Set(views.map((v) => v.lead.kind))).toEqual(new Set(["bhai", "icon"]));
    expect(new Set(views.map((v) => v.right))).toEqual(new Set(["pct", "none", "retry", "fix"]));
    expect(views.some((v) => v.em !== undefined && v.pct !== undefined)).toBe(false);
    expect(views.some((v) => v.pct !== undefined)).toBe(true);
  });
});

const photo = { id: 2, direction: "phone->pc", kind: "file", text: "beach.jpg", createdAt: NOW - 600_000, fromDevice: "iPhone", file: { name: "beach.jpg", size: 4_200_000, mime: "image/jpeg", state: "done", thumb: true } };
const sending = { id: 1, direction: "pc->phone", kind: "file", text: "report.pdf", createdAt: NOW - 60_000, fromDevice: "Pixel 8", deviceId: "d1", file: { name: "report.pdf", size: 5_000_000, mime: "application/pdf", state: "sending", thumb: false } };
const failed = { ...sending, id: 5, file: { ...sending.file, state: "failed" } };
const iphone = { id: "d2", name: "iPhone", connectedAt: 1, secure: false, connected: false };
const stripBase = {
  tab: "recent",
  query: "",
  filter: "all",
  draft: "",
  feed: [link, photo, sending],
  serverItems: null,
  devices: [pixel, iphone],
  pending: [],
  live: { 1: { id: 1, deviceId: "d1", direction: "pc->phone", name: "report.pdf", size: 5_000_000, done: 2_100_000, state: "sending" } },
  pinnedCount: 3,
  publicBlocked: false,
  showBhai: true,
  energy: "lively",
  reducedMotion: false,
  now: NOW,
};
const stripCases = {
  strip: {},
  failed: { feed: [failed, link], live: {} },
  noPhone: { feed: [], devices: [], pinnedCount: 0 },
  nothing: { feed: [], pinnedCount: 0 },
  public: { feed: [], devices: [{ ...pixel, connected: false }], publicBlocked: true },
  noMatch: { query: "invoice march", serverItems: [], searchFocused: true },
  pairing: { pending: [{ id: "r1", deviceName: "Pixel 8", code: "4719", createdAt: NOW }] },
  noBhai: { showBhai: false },
};
const stripFixture = path.resolve(here, "../../crates/glass/tests/fixtures/strip-views.json");
const strips = Object.fromEntries(Object.entries(stripCases).map(([name, o]) => [name, { surface: "strip", view: stripView({ ...stripBase, ...o }) }]));
const stripText = JSON.stringify(JSON.parse(JSON.stringify(strips)), null, 2) + "\n";

describe("the strip view model JSON the native side reads", () => {
  it("matches the Rust fixture, which a Rust test round-trips through serde", () => {
    if (process.env.UPDATE_VIEW_FIXTURE === "1") writeFileSync(stripFixture, stripText);
    expect(readFileSync(stripFixture, "utf8").replace(/\r\n/g, "\n")).toBe(stripText);
  });
});
