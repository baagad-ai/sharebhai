import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import type { PairedDevice } from "../pc/types";
import type { History } from "./views";

const NOW = Date.now();
const min = (n: number) => NOW - n * 60_000;

const LONG_NAME = "Screenshot_2026-12-11_at_17.41.22_final_final_v3_really_long_name_for_the_overlap_check.jpg";
const LONG_DEVICE = "Pixel 8 Pro of a person with a very long name";

export const fixtureDevices: PairedDevice[] = [
  { id: "d1", name: LONG_DEVICE, connectedAt: min(120), secure: true, connected: true },
  { id: "d2", name: "iPhone", connectedAt: min(900), secure: false, connected: false },
];

const imageFile = (state: string, name: string, thumb: boolean) => ({
  name,
  size: 4_200_000,
  mime: "image/jpeg",
  state,
  thumb,
});

export const fixtureFeed: FeedItem[] = [
  {
    id: 11,
    direction: "phone->pc",
    kind: "file",
    text: LONG_NAME,
    createdAt: min(3),
    fromDevice: LONG_DEVICE,
    deviceId: "d1",
    file: imageFile("done", LONG_NAME, true),
  },
  {
    id: 12,
    direction: "phone->pc",
    kind: "text",
    text: "Flight BA 142 lands at 18:05, terminal 5. Gate changes will be on the board.",
    createdAt: min(8),
    fromDevice: LONG_DEVICE,
    pinned: true,
    board: "Holiday ideas board",
  },
  {
    id: 13,
    direction: "phone->pc",
    kind: "text",
    text: "https://example.com/a/very/long/path/that/keeps/going/and/going/article?utm_source=share&utm_medium=phone",
    createdAt: min(12),
    fromDevice: "iPhone",
  },
  {
    id: 14,
    direction: "pc->phone",
    kind: "file",
    text: "Quarterly-planning-workbook-with-a-long-name-v12.xlsx",
    createdAt: min(20),
    file: {
      name: "Quarterly-planning-workbook-with-a-long-name-v12.xlsx",
      size: 880_000,
      mime: "application/vnd.ms-excel",
      state: "shelf",
      thumb: false,
    },
  },
  {
    id: 15,
    direction: "phone->pc",
    kind: "file",
    text: "report.pdf",
    createdAt: min(30),
    fromDevice: "iPhone",
    deviceId: "d2",
    file: { name: "report.pdf", size: 1_200_000, mime: "application/pdf", state: "done", thumb: false },
  },
  {
    id: 16,
    direction: "phone->pc",
    kind: "file",
    text: "holiday-video-from-the-beach.mp4",
    createdAt: min(31),
    fromDevice: LONG_DEVICE,
    deviceId: "d1",
    file: { name: "holiday-video-from-the-beach.mp4", size: 220_000_000, mime: "video/mp4", state: "receiving", thumb: true },
  },
  {
    id: 17,
    direction: "phone->pc",
    kind: "text",
    text: "Short note",
    createdAt: min(40),
    fromDevice: "iPhone",
  },
];

export const fixtureProgress: Record<number, Transfer> = {
  16: {
    id: 16,
    deviceId: "d1",
    direction: "phone->pc",
    name: "holiday-video-from-the-beach.mp4",
    size: 220_000_000,
    done: 90_000_000,
    state: "receiving",
  },
};

export const fixtureHistory: History = {
  feed: fixtureFeed,
  boards: [{ name: "Holiday ideas board", count: 1 }],
  counts: { total: fixtureFeed.length, unpinned: fixtureFeed.length - 1, pinned: 1, shelf: 1 },
  rev: 1,
  retentionDays: 30,
  retentionCount: 500,
};

export const fixtureThumbs = ["/ui/media/beach-480.webp", "/ui/media/cafe-480.webp", "/ui/media/dosa-480.webp"];

export const fixtureLook: FeedItem = {
  id: 21,
  direction: "phone->pc",
  kind: "file",
  text: "archive.zip",
  createdAt: min(5),
  fromDevice: LONG_DEVICE,
  deviceId: "d1",
  file: { name: "project-archive-with-a-long-name-2026-12-11.zip", size: 9_800_000, mime: "application/zip", state: "done", thumb: false },
};
