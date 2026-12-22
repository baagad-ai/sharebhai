import { readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";

export const INPUT_ROOTS = ["src/island", "src/ui", "src/shared", "scripts/fixtures"];
export const INPUT_FILES = ["scripts/native-oracle.mjs", "scripts/shadow-room.mjs", "scripts/oracle-inputs.mjs", "vite.config.ts", "island.html", "island-preview.html"];

const isTest = (name) => /\.test\.[a-z]+$/.test(name);

function walk(webRoot, rel, out) {
  const abs = path.join(webRoot, rel);
  for (const entry of readdirSync(abs).sort()) {
    const childRel = `${rel}/${entry}`;
    if (statSync(path.join(webRoot, childRel)).isDirectory()) walk(webRoot, childRel, out);
    else if (!isTest(entry)) out.push(childRel);
  }
}

export function oracleInputs(webRoot) {
  const out = [];
  for (const root of INPUT_ROOTS) walk(webRoot, root, out);
  for (const file of INPUT_FILES) out.push(file);
  return out.sort();
}

const MASK = 0xffffffffffffffffn;
const PRIME = 0x100000001b3n;

export function fnv1a(parts) {
  let h = 0xcbf29ce484222325n;
  for (const bytes of parts) {
    for (const b of bytes) h = ((h ^ BigInt(b)) * PRIME) & MASK;
  }
  return h.toString(16).padStart(16, "0");
}

export function hashInputs(webRoot) {
  const parts = [];
  for (const rel of oracleInputs(webRoot)) {
    parts.push(Buffer.from(rel, "utf8"), Buffer.from([0]));
    const raw = readFileSync(path.join(webRoot, rel));
    parts.push(raw.filter((b) => b !== 13), Buffer.from([0]));
  }
  return fnv1a(parts);
}
