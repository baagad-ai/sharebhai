import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const webRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const tokenFile = path.join(webRoot, "src/ui/tokens.css");

const fail = (message) => {
  console.error(`contrast: ${message}`);
  process.exit(1);
};

let source;
try {
  source = readFileSync(tokenFile, "utf8");
} catch {
  fail("src/ui/tokens.css is missing. It is the only place colours are defined, so there is nothing to check.");
}

const tokens = new Map();
for (const m of source.matchAll(/(--sb-[a-z0-9-]+)\s*:\s*([^;]+);/g)) tokens.set(m[1], m[2].replace(/\s+/g, " ").trim());

function expand(value, seen = new Set()) {
  return value.replace(/var\((--sb-[a-z0-9-]+)\)/g, (_, name) => {
    if (seen.has(name)) fail(`token ${name} refers to itself`);
    if (!tokens.has(name)) fail(`token ${name} is used but not defined in src/ui/tokens.css`);
    return expand(tokens.get(name), new Set([...seen, name]));
  });
}

const COLOUR = /#[0-9a-fA-F]{3,8}\b|rgba?\([^)]*\)/g;

function parse(text) {
  if (text.startsWith("#")) {
    const h = text.slice(1);
    const full = h.length === 3 ? [...h].map((c) => c + c).join("") : h;
    const n = parseInt(full.slice(0, 6), 16);
    const a = full.length === 8 ? parseInt(full.slice(6), 16) / 255 : 1;
    return { r: n >> 16, g: (n >> 8) & 255, b: n & 255, a };
  }
  const parts = text.slice(text.indexOf("(") + 1, -1).split(/[,\s/]+/).filter(Boolean).map(Number);
  return { r: parts[0], g: parts[1], b: parts[2], a: parts[3] ?? 1 };
}

const over = (fg, bg) => ({
  r: fg.r * fg.a + bg.r * (1 - fg.a),
  g: fg.g * fg.a + bg.g * (1 - fg.a),
  b: fg.b * fg.a + bg.b * (1 - fg.a),
  a: 1,
});

function colours(name) {
  if (!tokens.has(name)) fail(`token ${name} is not defined in src/ui/tokens.css`);
  const found = expand(tokens.get(name)).match(COLOUR);
  if (!found) fail(`token ${name} holds no colour`);
  return found.map(parse);
}

function lum({ r, g, b }) {
  const [R, G, B] = [r, g, b].map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * R + 0.7152 * G + 0.0722 * B;
}
const ratio = (a, b) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

const surfaces = ["--sb-shell", "--sb-card", "--sb-raised"];
const floor = colours("--sb-shell")[0];
const solid = (name) => over(colours(name)[0], floor);

const text = (fg) => surfaces.map((s) => [fg, s, 4.5, "text"]);
const on = (fg, list, min, kind) => list.map((s) => [fg, s, min, kind]);
const pairs = [
  ...text("--sb-text"),
  ...text("--sb-soft"),
  ...text("--sb-faint"),
  ...text("--sb-electric-text"),
  ...on("--sb-electric-text", ["--sb-electric-wash"], 4.5, "text"),
  ...on("--sb-ok", ["--sb-shell", "--sb-card"], 4.5, "text"),
  ...on("--sb-bad", ["--sb-shell", "--sb-card"], 4.5, "text"),
  ...on("--sb-amber", ["--sb-shell", "--sb-card"], 4.5, "text"),
  ...on("--sb-warn", surfaces, 4.5, "text"),
  ...on("--sb-pin", surfaces, 3, "ui"),
  ...on("--sb-presence-here", surfaces, 3, "ui"),
  ...on("--sb-presence-away", surfaces, 3, "ui"),
  ...on("--sb-electric", surfaces, 3, "ui"),
  ["--sb-on-electric", "--sb-electric", 4.5, "text"],
  ["--sb-on-bad", "--sb-bad", 4.5, "text"],
];

let failed = 0;
let checked = 0;
const report = (label, r, min) => {
  checked++;
  const ok = r >= min;
  if (!ok) failed++;
  console.log(`${ok ? "pass" : "FAIL"} ${r.toFixed(2).padStart(5)}:1 (min ${min})  ${label}`);
};

for (const [fg, bg, min, kind] of pairs) {
  report(`${kind}: ${fg} on ${bg}`, ratio(solid(fg), solid(bg)), min);
}
for (const fill of colours("--sb-primary")) {
  report("text: --sb-on-electric on each stop of --sb-primary", ratio(solid("--sb-on-electric"), over(fill, floor)), 4.5);
}
const focus = colours("--sb-focus-ring").pop();
for (const s of ["--sb-shell", "--sb-card", "--sb-raised"]) {
  report(`ring: --sb-focus-ring on ${s}`, ratio(over(focus, floor), solid(s)), 3);
}
const select = colours("--sb-selected-ring")[0];
for (const s of ["--sb-card", "--sb-raised"]) {
  report(`ring: --sb-selected-ring on ${s}`, ratio(over(select, floor), solid(s)), 3);
}

if (failed) fail(`${failed} of ${checked} role pairs are below WCAG AA`);
console.log(`contrast: ${checked} role pairs from src/ui/tokens.css meet WCAG AA`);
