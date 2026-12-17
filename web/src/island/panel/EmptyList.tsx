import type { EmptyAction } from "../state";
import { BhaiFace } from "../BhaiFace";
import { useContext } from "react";
import { FilesContext } from "../common";
import { Button, Icon } from "../../ui";
import type { PanelEmpty } from "./panelText";
import styles from "./Panel.module.css";

export function EmptyList({ empty, onAct }: { empty: PanelEmpty; onAct: (a: EmptyAction) => void }) {
  const ctx = useContext(FilesContext);
  return (
    <div className={styles.empty} data-ui="panel-empty">
      <BhaiFace state={empty.bhai} size={120} energy={ctx.energy} show={ctx.showBhai} />
      <b className={styles.emptyTitle}>{empty.heading}</b>
      <p className={styles.emptyText}>{empty.text}</p>
      <div className={styles.emptyActs}>
        {empty.actions.map((a) => (
          <Button
            key={a.id}
            variant={a.variant}
            icon={a.id === "pair" ? <Icon name="plus" size={16} /> : undefined}
            onClick={() => onAct(a.id)}
          >
            {a.label}
          </Button>
        ))}
      </div>
    </div>
  );
}
