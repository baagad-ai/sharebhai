export type StepsCaption = "setup" | "tour";

export function stepsCaption(format: StepsCaption, current: number, total: number): string {
  return format === "setup" ? `STEP ${current} OF ${total}` : `${current} OF ${total}`;
}
