import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";

export interface PendingRequest {
  id: string;
  deviceName: string;
  code: string;
  createdAt: number;
}

export interface PairedDevice {
  id: string;
  name: string;
  connectedAt: number;
  /** Last connection came over the https address. */
  secure: boolean;
  /** The phone has sharebhai open right now. */
  connected?: boolean;
}

/** The shape of GET /pc/api/state and of the "state" WebSocket message. */
export interface PcState {
  lanUrl: string;
  pairUrl: string;
  pairingExpiresAt: number;
  pending: PendingRequest[];
  devices: PairedDevice[];
  feed: FeedItem[];
  /** Recent PC clips: each paired phone's state, by item id. */
  clips: Record<string, Record<string, ClipState>>;
  pcClipboardPush: boolean;
  phoneClipboardToPc: boolean;
  serverWarnings: string[];
  retentionDays: number;
  retentionCount: number;
  /** Bumped on every change to saved history. */
  historyRev: number;
  historyCounts: { total: number; unpinned: number; pinned: number; shelf: number };
  boards: { name: string; count: number }[];
  maxFileBytes: number;
  /** The first-run setup was finished or skipped. */
  setupDone: boolean;
  /** The person opened the network address (after the firewall explanation). */
  lanEnabled: boolean;
  lan: { open: boolean; bound: boolean; error: string | null; public: boolean; publicBlocked: boolean };
  explorerMenu: boolean;
  startWithWindows: boolean;
  settingErrors: Partial<Record<"startWithWindows" | "explorerMenu", string>>;
  showBhai: boolean;
  bhaiEnergy: BhaiEnergy;
  rotatingLine: RotatingLine;
  lastWinkAt: number;
  lastTipAt: number;
  todayCount: number;
  /** The latest short line from the PC (a drop or a right-click send). */
  notice: { id: number; text: string };
  sendOutcome: SendOutcome;
  /** Files chosen in Explorer's Send to, waiting for a target. */
  pick: PickState | null;
  receiveDir: string;
  /** Files moving right now. */
  transfers: Transfer[];
  /** When a private clipboard copy was last skipped (ms), 0 for never. */
  privateSkippedAt: number;
  httpsUrl: string | null;
}

export type BhaiEnergy = "lively" | "calm" | "still";

export interface RotatingLine {
  lastItem: boolean;
  phonesHere: boolean;
  tips: boolean;
  today: boolean;
}

export interface SendOutcome {
  id: number;
  kind: "none" | "sent" | "failed";
  text: string;
  itemId: number | null;
}

export interface PickState {
  count: number;
  name: string;
  folders: number;
  errors?: Record<string, string>;
}

export type ClipState = "waiting" | "synced" | "copied";

export interface SecureSummary {
  fingerprintShort: string;
  fingerprintSha256: string;
  caCreatedAt: number;
  httpsUrl: string;
  hasAddress: boolean;
  devicesSecure: { deviceId: string; secure: boolean; lastSeenOrigin: string }[];
  /** Present only after Regenerate. */
  warning?: string;
}
