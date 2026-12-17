import { useRef } from "react";
import { Button, Field, Icon, IconButton } from "../ui";
import styles from "./home.module.css";

export interface ComposerProps {
  value: string;
  onChange: (v: string) => void;
  onSend: () => void;
  onFiles: (files: File[]) => void;
  onPaste: () => void;
  onTouch: () => void;
  enabled: boolean;
  hint?: string;
  problem?: string;
  autoFocus?: boolean;
}

export function Composer({ value, onChange, onSend, onFiles, onPaste, onTouch, enabled, hint, problem, autoFocus }: ComposerProps) {
  const picker = useRef<HTMLInputElement>(null);
  const rows = Math.min(5, Math.max(1, value.split("\n").length));
  return (
    <div className={styles.composer}>
      <div className={styles.composeRow}>
        <Field
          label="Text to send to your PC"
          hideLabel
          size="touch"
          pill
          rows={rows}
          value={value}
          disabled={!enabled}
          autoFocus={autoFocus}
          placeholder={enabled ? "Send text to your PC" : "Connect to your PC first"}
          onFocus={onTouch}
          onChange={(e) => onChange(e.target.value)}
        />
        <IconButton label="Send" size="touch" kind={enabled ? "primary" : "glass"} disabled={!enabled || !value.trim()} onClick={onSend}>
          <Icon name="send" />
        </IconButton>
      </div>
      <div className={styles.btnRow}>
        <Button
          size="touch"
          icon={<Icon name="file" size={16} />}
          disabled={!enabled}
          onClick={() => {
            onTouch();
            picker.current?.click();
          }}
        >
          Files
        </Button>
        <Button
          size="touch"
          icon={<Icon name="paste" size={16} />}
          disabled={!enabled}
          onClick={() => {
            onTouch();
            onPaste();
          }}
        >
          Paste
        </Button>
        <input
          ref={picker}
          type="file"
          multiple
          hidden
          onChange={(e) => {
            onFiles(Array.from(e.target.files ?? []));
            e.target.value = "";
          }}
        />
      </div>
      {problem && (
        <p className={styles.errLine} role="alert">
          <Icon name="alert" size={16} />
          {problem}
        </p>
      )}
      {hint && (
        <p className={styles.hint} role="status">
          {hint}
        </p>
      )}
    </div>
  );
}
