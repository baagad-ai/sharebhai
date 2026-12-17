import { stepsCaption, type StepsCaption } from "./caption";
import styles from "./Steps.module.css";

export interface StepsProps {
  current: number;
  total: number;
  caption: StepsCaption;
}

export function Steps({ current, total, caption }: StepsProps) {
  return (
    <div data-ui="steps" className={styles.steps}>
      {Array.from({ length: total }, (_, i) => (
        <i key={i} data-on={i < current || undefined} className={styles.pill} aria-hidden="true" />
      ))}
      <span className={styles.caption}>{stepsCaption(caption, current, total)}</span>
    </div>
  );
}
