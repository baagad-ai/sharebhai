import type { FeedItem } from "../shared/feed";
import type { PairedDevice } from "../pc/types";
import type { History } from "./views";

export const TOUR_DEVICE: PairedDevice = {
  id: "tour-pixel",
  name: "Pixel 8",
  connectedAt: 0,
  secure: false,
  connected: true,
};

export const CLIP = "Gate code 4471";
export const PHOTO = "/ui/media/beach-480.webp";

export function tourFeed(t: number): { note: FeedItem; clip: FeedItem; photo: FeedItem } {
  return {
    note: { id: 1, direction: "phone->pc", kind: "text", text: "Meet at the east gate at 6", createdAt: t - 9 * 60_000, fromDevice: TOUR_DEVICE.name },
    clip: { id: 2, direction: "pc->phone", kind: "text", text: CLIP, createdAt: t - 4_000 },
    photo: {
      id: 3,
      direction: "phone->pc",
      kind: "file",
      text: "beach.jpg",
      createdAt: t - 2_000,
      fromDevice: TOUR_DEVICE.name,
      deviceId: TOUR_DEVICE.id,
      file: { name: "beach.jpg", size: 1_800_000, mime: "image/jpeg", state: "done", thumb: true },
    },
  };
}

export const tourHistory = (feed: FeedItem[]): History => ({
  feed,
  boards: [],
  counts: { total: feed.length, unpinned: feed.length, pinned: 0, shelf: 0 },
  rev: 0,
  retentionDays: 30,
  retentionCount: 500,
});

export const TOUR_CARDS = [
  { id: "copy", title: "Copy here, paste there", line: "What you copy on this PC lands on your phone, and photos from the phone land in the strip." },
  { id: "drop", title: "Drag a file, or right-click it", line: "Drag a file to the top of the screen, or use Share with sharebhai in Explorer." },
  { id: "keys", title: "One shortcut, one hover", line: "Press Ctrl+Shift+Space, or point at the capsule, to open the strip." },
  { id: "private", title: "It stays yours", line: "Nothing leaves your Wi-Fi. No account. Private copies are never saved." },
] as const;
