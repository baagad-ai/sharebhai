/**
 * The old copy command. Plain HTTP pages have no navigator.clipboard, so this
 * must run synchronously inside a tap or click handler. Returns true on success.
 */
export function copyViaCommand(text: string): boolean {
  const ta = document.createElement("textarea");
  ta.className = "offscreen";
  ta.value = text;
  ta.setAttribute("readonly", "");
  ta.setAttribute("aria-hidden", "true");
  document.body.append(ta);
  ta.focus();
  ta.select();
  ta.setSelectionRange(0, text.length);
  let ok = false;
  try {
    ok = document.execCommand("copy");
  } catch {
    ok = false;
  }
  ta.remove();
  return ok;
}
