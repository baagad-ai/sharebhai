import { Button, Field } from "../../ui";
import styles from "./BoardForm.module.css";

export function BoardForm({
  name,
  setName,
  boards,
  onSave,
  onBack,
}: {
  name: string;
  setName: (n: string) => void;
  boards: string[];
  onSave: (n: string) => void;
  onBack: () => void;
}) {
  return (
    <form
      className={styles.form}
      data-ui="board-form"
      onSubmit={(e) => {
        e.preventDefault();
        if (name.trim()) onSave(name);
      }}
    >
      <Field
        label="Board name"
        hideLabel
        autoFocus
        value={name}
        onChange={(e) => setName(e.target.value)}
        placeholder="Board name"
        maxLength={40}
      />
      {boards.length > 0 && (
        <span className={styles.chips} role="group" aria-label="Boards in use">
          {boards.slice(0, 6).map((b) => (
            <button key={b} type="button" className={styles.chip} onClick={() => onSave(b)}>
              {b}
            </button>
          ))}
        </span>
      )}
      <span className={styles.actions}>
        <Button variant="quiet" size="compact" onClick={onBack}>
          Back
        </Button>
        <Button variant="primary" size="compact" type="submit" disabled={!name.trim()}>
          Save
        </Button>
      </span>
    </form>
  );
}
