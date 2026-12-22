import { useState, type RefObject } from "react";
import type { AutoRead } from "./autoRead";
import { Bhai, Button, Chip, Icon, Notice, Sheet } from "../ui";
import type { SecureState } from "./secureInfo";
import styles from "./connection.module.css";

export interface ConnSheetProps {
  open: boolean;
  opener?: RefObject<HTMLElement | null>;
  name: string;
  host: string;
  secure: boolean;
  secureState: SecureState;
  install: { available: boolean; run: () => Promise<void> };
  auto: AutoRead;
  canReadClipboard: boolean;
  send: (text: string) => boolean;
  onSecure: () => void;
  onClose: () => void;
}

export function ConnSheet({ open, opener, name, host, secure, secureState, install, auto, canReadClipboard, send, onSecure, onClose }: ConnSheetProps) {
  const [note, setNote] = useState<{ ok: boolean; text: string } | null>(null);
  const sendClipboard = async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (!text.trim()) return setNote({ ok: false, text: "Your clipboard has no text." });
      setNote(send(text) ? { ok: true, text: "Sent." } : { ok: false, text: "Could not send. Check the connection." });
    } catch {
      setNote({ ok: false, text: "The browser did not allow reading the clipboard. Tap again and choose Allow." });
    }
  };
  return (
    <Sheet open={open} label="Connection" onClose={onClose} opener={opener}>
      <div className={styles.sheetHead}>
        <Bhai state="rest" size={48} label="Rest" />
        <b>Connection</b>
      </div>
      <div className={styles.kv}>
        <span>This phone</span>
        <span>{name}</span>
      </div>
      <div className={styles.kv}>
        <span>Your PC</span>
        <span className={styles.addr}>{host}</span>
      </div>
      <div className={styles.kv}>
        <span>Link</span>
        <Chip tone={secure ? "ok" : "warn"} dot>
          {secure ? "Secured with HTTPS" : "Plain HTTP"}
        </Chip>
      </div>
      <p className={styles.sheetNote}>
        {secure
          ? `Trusted HTTPS is on. ${canReadClipboard ? "This browser can read your clipboard when you tap." : "This browser cannot read the clipboard."}`
          : "Anyone on your Wi-Fi could read what you send."}
      </p>
      {auto.available && (
        <div className={styles.kv} data-strong>
          <span>Send copies when I open sharebhai</span>
          <Button size="touch" aria-pressed={auto.pref === "on"} onClick={() => (auto.pref === "on" ? auto.setOn(false) : auto.allow())}>
            {auto.pref === "on" ? "On · Turn off" : "Off · Turn on"}
          </Button>
        </div>
      )}
      {auto.available && auto.pref === "on" && auto.blocked && (
        <p className={styles.sheetNote} role="status">
          The browser blocked reading the clipboard. Allow it in this site's settings, or turn this off.
        </p>
      )}
      {!secure && !secureState.info && secureState.why && (
        <div className={styles.sheetNotice}>
          <Notice tone="warn" title="Can't secure this phone yet" icon={<Icon name="alert" />}>
            {secureState.why}
          </Notice>
        </div>
      )}
      <div className={styles.sheetActions}>
        {!secure && secureState.info && (
          <Button size="touch" variant="primary" wide icon={<Icon name="lock" size={16} />} onClick={onSecure}>
            Secure this device
          </Button>
        )}
        {secure && canReadClipboard && (
          <Button size="touch" variant="primary" wide icon={<Icon name="paste" size={16} />} onClick={sendClipboard}>
            Send my clipboard
          </Button>
        )}
        {secure && install.available && (
          <Button size="touch" wide icon={<Icon name="plus" size={16} />} onClick={() => void install.run()}>
            Install as app
          </Button>
        )}
        <Button size="touch" wide onClick={onClose}>
          Close
        </Button>
      </div>
      {note && (
        <p className={note.ok ? styles.sent : styles.sentBad} role="status">
          {note.text}
        </p>
      )}
    </Sheet>
  );
}
