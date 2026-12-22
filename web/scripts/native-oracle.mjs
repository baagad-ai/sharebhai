import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import net from "node:net";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { shadowReach } from "./shadow-room.mjs";
import { hashInputs, INPUT_FILES, INPUT_ROOTS } from "./oracle-inputs.mjs";

const webRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const viteBin = path.join(webRoot, "node_modules", "vite", "bin", "vite.js");
const outDir = "dist-layout";
const target = path.join(webRoot, "..", "target", "native-oracle");

export const SCALES = [1, 1.25, 1.5, 2];
export const REACH = { left: 56, right: 56, top: 30, bottom: 82 };
const CHROMIUM_ARGS = ["--disable-lcd-text", "--force-color-profile=srgb"];
const STATE_SOURCES = [
  { file: "src/island/p2States.tsx", view: "p2" },
  { file: "src/island/p3States.tsx", view: "p3" },
];
const SKIP = (id) => id.startsWith("live-") || id === "rest-long" || id.startsWith("menu");
export const STEPS = {
  "strip-files": [{ chip: "Files" }],
  "strip-nomatch": [{ search: "invoice march" }],
  "strip-nopinned": [{ tab: "Pinned" }],
  "strip-hover-copy": [{ hover: 'button:has-text("Copy")' }],
  "strip-hover-tab": [{ hover: '[role="tab"]:has-text("Pinned")' }],
  "strip-hover-chip": [{ hover: 'button:has-text("Photos and videos")' }],
  "strip-press-copy": [{ press: 'button:has-text("Copy")' }],
  "strip-focus-card": [{ focus: '[data-ui="card"]' }],
  "strip-focus-chip": [{ focus: 'button:has-text("Photos and videos")' }],
};

const fail = (message) => {
  console.error(`native-oracle: ${message}`);
  process.exit(1);
};

export const SURFACE_OF_MODE = { rest: "rest", peek: "peek", drop: "drop", pick: "pick", strip: "strip" };
const SETTLED_KIND = { "peek-copied": "copied", "peek-blocked": "blocked" };

export function stateIds(source) {
  return [...source.matchAll(/\{\s*id: "([^"]+)",\s*mode: "(rest|peek|drop|pick|strip)"/g)].map((m) => ({ id: m[1], mode: m[2] })).filter((st) => !SKIP(st.id));
}

export const restStateIds = (source) => stateIds(source).filter((st) => st.mode === "rest").map((st) => st.id);

export function viewJson(view) {
  return JSON.stringify(view, null, 2);
}

const isObject = (v) => typeof v === "object" && v !== null && !Array.isArray(v);

const SHAPES = {
  rest: (v, bad) => {
    if (!isObject(v.lead) || (v.lead.kind !== "bhai" && v.lead.kind !== "icon")) bad('view.lead.kind must be "bhai" or "icon"');
    if (typeof v.text !== "string") bad("view.text must be a string");
    for (const key of ["transfer", "error"]) if (typeof v[key] !== "boolean") bad("view." + key + " must be a boolean");
    if (!Number.isInteger(v.phones) || v.phones < 0) bad("view.phones must be a whole number");
    for (const key of ["tone", "right"]) if (typeof v[key] !== "string") bad("view." + key + " must be a string");
  },
  peek: (v, bad) => {
    if (!isObject(v.lead) || (v.lead.kind !== "bhai" && v.lead.kind !== "icon")) bad('view.lead.kind must be "bhai" or "icon"');
    if (typeof v.title !== "string") bad("view.title must be a string");
    if (v.role !== "status" && v.role !== "alertDialog") bad('view.role must be "status" or "alertDialog"');
    if (!isObject(v.body) || typeof v.body.kind !== "string") bad("view.body.kind must be a string");
    for (const key of ["errors", "actions"]) if (!Array.isArray(v[key])) bad("view." + key + " must be an array");
    if (typeof v.held !== "boolean") bad("view.held must be a boolean");
  },
  drop: (v, bad) => {
    for (const key of ["title", "hint"]) if (typeof v[key] !== "string") bad("view." + key + " must be a string");
    if (!Array.isArray(v.targets)) bad("view.targets must be an array");
  },
  pick: (v, bad) => {
    for (const key of ["heading", "shownHeading", "hint"]) if (typeof v[key] !== "string") bad("view." + key + " must be a string");
    if (!isObject(v.cancel)) bad("view.cancel must be a button");
    if (!Array.isArray(v.targets) || !Array.isArray(v.errors)) bad("view.targets and view.errors must be arrays");
    if (typeof v.busy !== "boolean") bad("view.busy must be a boolean");
  },
};

SHAPES.strip = (v, bad) => {
  for (const key of ["tabs", "pairings", "cards", "filters", "devices"]) if (!Array.isArray(v[key])) bad("view." + key + " must be an array");
  for (const key of ["tab", "query", "draft"]) if (typeof v[key] !== "string") bad("view." + key + " must be a string");
  for (const key of ["composer", "publicFix", "searchFocused"]) if (typeof v[key] !== "boolean") bad("view." + key + " must be a boolean");
  if (v.empty !== undefined && !isObject(v.empty)) bad("view.empty must be an object when present");
  if (Array.isArray(v.cards) && v.cards.length === 0 && v.empty === undefined) bad("view.empty is required when there are no cards");
};

export function checkViewShape(id, view, surface = "rest") {
  if (!view || view.surface !== surface || !isObject(view.view)) {
    return [id + ': window.__islandView must be {"surface":"' + surface + '","view":{...}}'];
  }
  const problems = [];
  SHAPES[surface](view.view, (why) => problems.push(id + ": " + why));
  return problems;
}

export function settled(id, view) {
  const want = SETTLED_KIND[id];
  return want === undefined || view?.view?.kind === want;
}

export function pickClip(shell, reach) {
  return { x: shell.x - reach.left, y: shell.y - reach.top, width: shell.w + reach.left + reach.right, height: shell.h + reach.top + reach.bottom };
}

function freePort() {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

function build() {
  const result = spawnSync(process.execPath, [viteBin, "build", "--mode", "layout"], { cwd: webRoot, stdio: "inherit" });
  if (result.status !== 0) fail("vite build for the preview pages failed");
}

async function serve(port) {
  const child = spawn(process.execPath, [viteBin, "preview", "--outDir", outDir, "--host", "127.0.0.1", "--port", String(port), "--strictPort"], {
    cwd: webRoot,
    stdio: ["ignore", "ignore", "inherit"],
  });
  let exited = false;
  child.once("exit", () => {
    exited = true;
  });
  for (let i = 0; i < 100; i++) {
    if (exited) fail("vite preview exited before it was ready");
    try {
      const res = await fetch(`http://127.0.0.1:${port}/island-preview.html`);
      if (res.ok) return child;
    } catch {
      await new Promise((r) => setTimeout(r, 100));
    }
  }
  child.kill();
  fail("vite preview did not become ready");
}

function option(name) {
  const at = process.argv.indexOf(name);
  return at >= 0 ? process.argv[at + 1] : undefined;
}

const PLACE = "html, body { background: transparent !important; } .shell, .shade { top: " + REACH.top + "px !important; left: " + REACH.left + "px !important; transform: none !important; }";

async function runStep(page, step) {
  if (step.chip) await page.locator("button", { hasText: new RegExp("^" + step.chip + "$") }).first().click();
  else if (step.tab) await page.locator('[role="tab"]', { hasText: step.tab }).click();
  else if (step.search) await page.locator('input[aria-label="Search history"]').fill(step.search);
  else if (step.hover) await page.locator(step.hover).first().hover();
  else if (step.press) {
    await page.locator(step.press).first().hover();
    await page.mouse.down();
  } else if (step.focus) {
    await page.keyboard.press("Shift");
    await page.locator(step.focus).first().focus();
  }
  await page.waitForTimeout(700);
}

async function capture(browser, base, id, scale, route = "p2") {
  const waitFor = SETTLED_KIND[id];
  const context = await browser.newContext({ viewport: { width: 1280, height: 400 }, deviceScaleFactor: scale, colorScheme: "dark" });
  try {
    const page = await context.newPage();
    await page.goto(`${base}/island-preview.html?view=${route}&state=${encodeURIComponent(id)}`);
    await page.addStyleTag({ content: PLACE });
    await page.waitForSelector(".shell");
    for (const step of STEPS[id] ?? []) await runStep(page, step);
    const shellSize = await page.evaluate(() => {
      const r = document.querySelector(".shell").getBoundingClientRect();
      return { w: r.width, h: r.height };
    });
    const viewport = { width: Math.ceil(shellSize.w + REACH.left + REACH.right), height: Math.ceil(shellSize.h + REACH.top + REACH.bottom) };
    await page.setViewportSize(viewport);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForFunction((kind) => window.__islandView !== undefined && (!kind || window.__islandView.view.kind === kind), waitFor, { timeout: 5000 });
    await page.waitForTimeout(250);
    const measured = await page.evaluate(() => {
      const shell = document.querySelector(".shell").getBoundingClientRect();
      const shade = document.querySelector(".shade");
      return { shell: { x: shell.x, y: shell.y, w: shell.width, h: shell.height }, shadow: getComputedStyle(shade).boxShadow };
    });
    const reach = shadowReach(measured.shadow);
    const top = Math.max(0, ...measured.shadow.split(/,(?![^(]*\))/).filter((l) => !l.includes("inset")).map((l) => {
      const n = [...l.matchAll(/(-?[\d.]+)px/g)].map((m) => Number(m[1]));
      return n.length < 3 ? 0 : Math.max(0, n[2] + (n[3] ?? 0)) - n[1];
    }));
    for (const [side, want] of [["left", REACH.left], ["right", REACH.right], ["bottom", REACH.bottom]]) {
      if (reach[side] > want + 0.5) fail(`${id}: the shadow reaches ${reach[side]} px ${side}, past the ${want} px clip`);
    }
    if (top > REACH.top + 0.5) fail(`${id}: the shadow reaches ${top} px up, past the ${REACH.top} px clip`);
    const clip = { x: 0, y: 0, width: viewport.width, height: viewport.height };
    const expected = pickClip(measured.shell, REACH);
    if (expected.x !== 0 || expected.y !== 0) fail(id + "@" + scale + ": the shell is not where the clip expects it (" + expected.x + ", " + expected.y + ")");
    const viewBefore = await page.evaluate(() => window.__islandView);
    const png = await page.screenshot({ omitBackground: true, clip, animations: "disabled", caret: "hide" });
    const boxes = await page.evaluate(({ x, y }) => window.__islandBoxes(x, y), { x: clip.x, y: clip.y });
    const view = await page.evaluate(() => window.__islandView);
    if (!settled(id, view) || JSON.stringify(view) !== JSON.stringify(viewBefore)) fail(id + "@" + scale + ": the view changed while the screenshot was taken");
    return { png, boxes: { clip, ...boxes }, view };
  } finally {
    await context.close();
  }
}

async function main() {
  if (!existsSync(viteBin)) fail("web dependencies are missing. Run: npm --prefix web ci");
  const wanted = option("--states");
  const all = STATE_SOURCES.flatMap(({ file, view }) => stateIds(readFileSync(path.join(webRoot, file), "utf8")).map((st) => ({ ...st, view })));
  const states = wanted ? wanted.split(",").map((id) => all.find((st) => st.id === id) ?? fail("unknown state " + id)) : all;
  const ids = states.map((st) => st.id);
  const scales = option("--scales") ? option("--scales").split(",").map(Number) : SCALES;
  if (ids.length === 0) fail(`no states found`);
  const { chromium } = await import("playwright");
  let browser;
  try {
    browser = await chromium.launch({ args: CHROMIUM_ARGS });
  } catch (error) {
    fail(`Playwright Chromium is not installed or will not start (${String(error.message).split("\n")[0]}). Fix: npx --prefix web playwright install chromium`);
  }
  const inputsHash = hashInputs(webRoot);
  build();
  const port = await freePort();
  const server = await serve(port);
  const base = `http://127.0.0.1:${port}`;
  const problems = [];
  let files = 0;
  try {
    for (const { id, mode, view } of states) {
      const dir = path.join(target, id);
      mkdirSync(dir, { recursive: true });
      const scaleBoxes = {};
      let firstView;
      for (const scale of scales) {
        const shot = await capture(browser, base, id, scale, view);
        problems.push(...checkViewShape(id, shot.view, SURFACE_OF_MODE[mode]));
        const text = viewJson(shot.view);
        if (firstView === undefined) firstView = text;
        else if (text !== firstView) problems.push(`${id}: the view model changed between scales ${scales[0]} and ${scale}`);
        scaleBoxes[String(scale)] = shot.boxes;
        writeFileSync(path.join(dir, `${id}@${scale}.png`), shot.png);
        files++;
      }
      writeFileSync(path.join(dir, "view.json"), firstView + "\n");
      writeFileSync(path.join(dir, "boxes.json"), JSON.stringify({ state: id, scales: scaleBoxes }, null, 2) + "\n");
    }
    mkdirSync(target, { recursive: true });
    const stamp = new Date().toISOString();
    writeFileSync(path.join(target, "manifest.json"), JSON.stringify({ hash: inputsHash, writtenAt: stamp, roots: INPUT_ROOTS, files: INPUT_FILES }, null, 2) + "\n");
    writeFileSync(path.join(target, "index.json"), JSON.stringify({ states: ids, scales, chromium: browser.version(), args: CHROMIUM_ARGS, reach: REACH }, null, 2) + "\n");
  } finally {
    server.kill();
    await browser.close();
  }
  if (problems.length > 0) {
    for (const p of problems) console.error(`native-oracle: ${p}`);
    process.exit(1);
  }
  console.log(`native-oracle: ${ids.length} states x ${scales.length} scales, ${files} PNGs in ${path.relative(process.cwd(), target) || target}`);
}

if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) await main();
