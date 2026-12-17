import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { scan } from "./ui-rules-scan.mjs";

const webRoot = process.env.UI_RULES_ROOT
  ? path.resolve(process.env.UI_RULES_ROOT)
  : path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

const LIGHT_MODE_EXEMPT = [];
const TOKEN_FILE = "src/ui/tokens.css";
const BRAND_TOKEN_FILE = path.join(webRoot, "..", "brand", "src", "tokens.css");

const LIGHT = /prefers-color-scheme|color-scheme\s*:[^;]*\blight\b|<meta[^>]*name="color-scheme"[^>]*content="[^"]*\blight\b/g;

function walk(dir) {
  const out = [];
  for (const entry of readdirSync(path.join(webRoot, dir), { withFileTypes: true })) {
    const rel = `${dir}/${entry.name}`;
    if (entry.isDirectory()) out.push(...walk(rel));
    else if (/\.(css|tsx?|html)$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) && !entry.name.endsWith(".d.ts")) out.push(rel);
  }
  return out;
}

const read = (rel) => readFileSync(path.join(webRoot, rel), "utf8");
const strip = (text) => text.replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, " "));
const lineOf = (text, index) => text.slice(0, index).split("\n").length;

const files = [...walk("src"), ...readdirSync(webRoot).filter((f) => f.endsWith(".html"))];
const problems = [];

for (const rel of files) {
  if (LIGHT_MODE_EXEMPT.includes(rel)) continue;
  const text = strip(read(rel));
  for (const m of text.matchAll(LIGHT)) {
    problems.push(
      `${rel}:${lineOf(text, m.index)} has a light-mode rule (${m[0].slice(0, 40)}). sharebhai is dark only: remove the light branch and keep the dark values in src/ui/tokens.css.`,
    );
  }
}

if (existsSync(path.join(webRoot, TOKEN_FILE))) {
  const lf = (text) => text.replace(/\r\n/g, "\n");
  if (!existsSync(BRAND_TOKEN_FILE)) {
    problems.push(`brand/src/tokens.css is missing. It must hold the same tokens as ${TOKEN_FILE}: restore it as a copy of ${TOKEN_FILE}.`);
  } else if (lf(read(TOKEN_FILE)) !== lf(readFileSync(BRAND_TOKEN_FILE, "utf8"))) {
    problems.push(`${TOKEN_FILE} and brand/src/tokens.css differ. They are one token set: change both together so they match byte for byte (line endings aside).`);
  }
}

if (existsSync(path.join(webRoot, "public", "ui", "glass"))) {
  problems.push("public/ui/glass still ships glass-era art. The brand draws line icons: move the folder out of the repo and use <Icon name=...> from src/ui.");
}

for (const rel of files) {
  if (rel === TOKEN_FILE) continue;
  for (const f of scan(rel, read(rel))) problems.push(`${rel}:${f.line} ${f.message}.`);
}

if (problems.length) {
  for (const p of problems) console.error(`ui-rules: ${p}`);
  console.error(`ui-rules: ${problems.length} problem(s)`);
  process.exit(1);
}
console.log(`ui-rules: ${files.length} files ok`);
