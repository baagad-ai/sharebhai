import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import { staticProgress } from "../pc/progressStore";
import type { Session } from "./useSession";
import type { SecureInfo } from "./secureApi";
import type { Upload } from "./uploads";

export const NOW = 1_800_000_000_000;
const m = (n: number) => NOW - n * 60_000;
const d = (n: number) => NOW - n * 86_400_000;

const file = (name: string, size: number, mime: string, state = "done") => ({ name, size, mime, state, thumb: false });

export const PASSWORD = "Wi-Fi password for the studio: blue-heron-42";

export const FEED: FeedItem[] = [
  { id: 1, direction: "pc->phone", kind: "text", text: PASSWORD, createdAt: m(0) },
  { id: 2, direction: "pc->phone", kind: "file", text: "report-march.pdf", createdAt: m(2), file: file("report-march.pdf", 5_000_000, "application/pdf", "offered") },
  { id: 3, direction: "phone->pc", kind: "text", text: "Meet at the east gate at 6. Gate code 4471.", createdAt: m(4) },
  { id: 4, direction: "phone->pc", kind: "file", text: "beach.jpg", createdAt: m(12), file: file("beach.jpg", 1_820_000, "image/jpeg") },
];

export const SEARCHABLE: FeedItem[] = [
  { id: 1, direction: "pc->phone", kind: "text", text: "The invoice for March is in the shared folder.", createdAt: m(2) },
  { id: 2, direction: "phone->pc", kind: "file", text: "invoice-0412.pdf", createdAt: d(3), file: file("invoice-0412.pdf", 240_000, "application/pdf") },
  { id: 3, direction: "pc->phone", kind: "text", text: "https://www.openstreetmap.org/search?query=Indiranagar%20Metro%20Station", createdAt: m(40) },
  { id: 4, direction: "phone->pc", kind: "text", text: "Meet at the east gate at 6", createdAt: m(95) },
];

export const AWAY_FEED: FeedItem[] = [
  { id: 1, direction: "pc->phone", kind: "text", text: PASSWORD, createdAt: m(60) },
  { id: 2, direction: "pc->phone", kind: "file", text: "report-march.pdf", createdAt: m(60), file: file("report-march.pdf", 5_000_000, "application/pdf", "offered") },
];

const upload = (key: number, name: string, size: number, type: string, over: Partial<Upload>): Upload => ({
  key,
  name,
  size,
  file: new File([], name, { type }),
  status: "queued",
  sent: 0,
  ...over,
});

export const UPLOADS: Upload[] = [
  upload(1, "trail.jpg", 3_100_000, "image/jpeg", { status: "sending", sent: 1_922_000 }),
  upload(2, "clip.mp4", 48_000_000, "video/mp4", {}),
  upload(3, "sunset.jpg", 2_400_000, "image/jpeg", { status: "done", sent: 2_400_000 }),
  upload(4, "backup.zip", 800_000_000, "application/zip", { status: "error", error: "The connection dropped. Try again.", retryable: true }),
  upload(5, "holiday.mov", 5_000_000_000, "video/quicktime", { status: "error", error: "That file is over 4 GB, the limit set on the PC.", retryable: false }),
];

export const TRANSFERS: Record<number, Transfer> = {};

const noop = () => undefined;

export function session(over: Partial<Session> = {}): Session {
  return {
    state: { phase: "connected", name: "Pixel 8" },
    items: FEED,
    progress: staticProgress(TRANSFERS),
    uploads: [],
    sendFiles: noop,
    cancelUpload: noop,
    resendUpload: noop,
    removeUpload: noop,
    clearUploads: noop,
    download: async () => "",
    problem: "",
    send: () => true,
    reportCopied: noop,
    secureAsk: 0,
    ...over,
  };
}

export const INFO: SecureInfo = {
  fingerprintShort: "7F3A91C20B5E44D8",
  fingerprintSha256: "",
  httpsUrl: "https://192.168.1.24:8443",
  caDownloadUrl: "/secure/ca.crt",
  profileUrl: "/secure/sharebhai.mobileconfig",
};

export const HTTPS_DOWN = "The secure address is not running on this PC. On the PC, quit sharebhai from the tray and open it again.";
