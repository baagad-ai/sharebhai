import { copyViaCommand } from "../shared/copy";

/** localhost is a secure context, so navigator.clipboard works; fall back if it is refused. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return copyViaCommand(text);
  }
}
