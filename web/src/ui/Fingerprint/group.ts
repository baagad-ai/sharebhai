export function groupFingerprint(value: string): string[] {
  const hex = value.replace(/[^0-9a-fA-F]/g, "").toUpperCase();
  return hex.match(/.{1,4}/g) ?? [];
}
