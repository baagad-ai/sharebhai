import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { gzipSync } from "node:zlib";
import { REPO, Server, loadHistory, median, removeTree, sleep, tempRoot } from "./common.mjs";

const IDLE_MS = 10000;
const LOAD_SETTLE_MS = 3000;
const ISLAND_VIEWPORT = { width: 1360, height: 860 };
const PHONE_VIEWPORT = { width: 390, height: 844 };
const DIST = join(REPO, "web", "dist");

async function loadPlaywright() {
  const entry = join(REPO, "web", "node_modules", "playwright", "index.mjs");
  return import(pathToFileURL(entry).href);
}

async function launchBrowser(playwright) {
  try {
    return { browser: await playwright.chromium.launch({ headless: true }), via: "playwright chromium (headless)" };
  } catch {
    return { browser: await playwright.chromium.launch({ headless: true, channel: "msedge" }), via: "installed Microsoft Edge (headless)" };
  }
}

async function metricsOf(cdp) {
  const { metrics } = await cdp.send("Performance.getMetrics");
  return Object.fromEntries(metrics.map((m) => [m.name, m.value]));
}

async function animationCounts(page) {
  return page.evaluate(() => {
    const running = document.getAnimations().filter((a) => a.playState === "running");
    const infinite = running.filter((a) => a.effect && a.effect.getComputedTiming().iterations === Infinity);
    return { running: running.length, infinite: infinite.length };
  });
}

async function idleDeltas(cdp) {
  const a = await metricsOf(cdp);
  await sleep(IDLE_MS);
  const b = await metricsOf(cdp);
  const d = (k) => b[k] - a[k];
  return {
    task_ms: d("TaskDuration") * 1000,
    script_ms: d("ScriptDuration") * 1000,
    layout_ms: d("LayoutDuration") * 1000,
    layout_count: d("LayoutCount"),
    recalc_style_count: d("RecalcStyleCount"),
    js_heap_mb: b.JSHeapUsedSize / (1024 * 1024),
    nodes: b.Nodes,
  };
}

async function islandRun(browser, server, openStrip) {
  const context = await browser.newContext({ viewport: ISLAND_VIEWPORT });
  try {
    const page = await context.newPage();
    await page.goto(`${server.base}/island`, { waitUntil: "load" });
    await sleep(LOAD_SETTLE_MS);
    if (openStrip) {
      const has = await page.evaluate(() => typeof window.__island?.toggle === "function");
      if (!has) throw new Error("window.__island.toggle is not exposed");
      await page.evaluate(() => window.__island.toggle());
      await sleep(1500);
    }
    const cdp = await context.newCDPSession(page);
    await cdp.send("Performance.enable");
    const idle = await idleDeltas(cdp);
    const anim = await animationCounts(page);
    return { ...idle, animations_running: anim.running, animations_infinite: anim.infinite };
  } finally {
    await context.close();
  }
}

async function phoneRun(browser, server, session) {
  const context = await browser.newContext({ viewport: PHONE_VIEWPORT, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
  try {
    await context.addInitScript((token) => localStorage.setItem("ps_session", token), session);
    const page = await context.newPage();
    const cdp = await context.newCDPSession(page);
    await cdp.send("Network.enable");
    await cdp.send("Performance.enable");
    let requests = 0;
    let bytes = 0;
    const sockets = new Set();
    cdp.on("Network.requestWillBeSent", () => requests++);
    cdp.on("Network.webSocketCreated", (e) => sockets.add(e.requestId));
    cdp.on("Network.loadingFinished", (e) => {
      if (!sockets.has(e.requestId)) bytes += e.encodedDataLength;
    });
    let atLoad = null;
    page.once("load", () => {
      atLoad = { requests, bytes };
    });
    await page.goto(`${server.base}/`, { waitUntil: "load" });
    await sleep(LOAD_SETTLE_MS);
    const timing = await page.evaluate(() => {
      const nav = performance.getEntriesByType("navigation")[0];
      const fcp = performance.getEntriesByName("first-contentful-paint")[0];
      return { load_ms: nav.loadEventEnd, fcp_ms: fcp ? fcp.startTime : null };
    });
    const afterLoad = { requests, bytes };
    const idle = await idleDeltas(cdp);
    return {
      ...timing,
      requests_at_load: atLoad?.requests ?? null,
      bytes_at_load: atLoad?.bytes ?? null,
      requests_after_3s: afterLoad.requests,
      bytes_after_3s: afterLoad.bytes,
      ...idle,
    };
  } finally {
    await context.close();
  }
}

function medianOf(runs) {
  const out = {};
  for (const k of Object.keys(runs[0])) out[k] = median(runs.map((r) => r[k]));
  return out;
}

const UNITS = { task_ms: "ms/10s", script_ms: "ms/10s", layout_ms: "ms/10s", layout_count: "count/10s", recalc_style_count: "count/10s", js_heap_mb: "MB", nodes: "nodes", animations_running: "count", animations_infinite: "count", load_ms: "ms", fcp_ms: "ms", requests_at_load: "requests", bytes_at_load: "bytes", requests_after_3s: "requests", bytes_after_3s: "bytes" };

async function record(results, prefix, repeat, fn) {
  const runs = [];
  for (let i = 0; i < repeat; i++) runs.push(await fn());
  const m = medianOf(runs);
  for (const [k, v] of Object.entries(m)) {
    results.set(`${prefix}.${k}`, v, UNITS[k], runs.map((r) => r[k]));
  }
}

function followAssets(entry) {
  const html = readFileSync(join(DIST, entry), "utf8");
  const refs = new Set();
  for (const m of html.matchAll(/(?:src|href)="(\/assets\/[^"]+)"/g)) refs.add(m[1]);
  const queue = [...refs];
  while (queue.length) {
    const ref = queue.pop();
    const file = join(DIST, ref);
    if (!existsSync(file)) continue;
    const text = ref.endsWith(".js") || ref.endsWith(".css") ? readFileSync(file, "utf8") : "";
    const found = ref.endsWith(".js")
      ? [...text.matchAll(/(?:from|import)\s*["']\.\/([^"']+\.(?:js|css))["']/g)].map((m) => `/assets/${m[1]}`)
      : [...text.matchAll(/url\(\s*["']?([^)"']+\.(?:woff2?|ttf))["']?\s*\)/g)].map((m) => (m[1].startsWith("/") ? m[1] : join(dirname(ref), m[1]).replaceAll("\\", "/")));
    for (const f of found) {
      if (!refs.has(f)) {
        refs.add(f);
        queue.push(f);
      }
    }
  }
  return [...refs];
}

function distSizes(results) {
  for (const [name, entry] of [
    ["phone", "phone.html"],
    ["island", "island.html"],
  ]) {
    const refs = followAssets(entry);
    const sum = (filter) => {
      let raw = 0;
      let gz = 0;
      for (const r of refs.filter(filter)) {
        const buf = readFileSync(join(DIST, r));
        raw += buf.length;
        gz += gzipSync(buf, { level: 6 }).length;
      }
      return { raw, gz };
    };
    const groups = {
      js: sum((r) => r.endsWith(".js")),
      css: sum((r) => r.endsWith(".css")),
      fonts_woff2: sum((r) => r.endsWith(".woff2")),
      fonts_all: sum((r) => /\.(woff2?|ttf)$/.test(r)),
    };
    for (const [g, v] of Object.entries(groups)) {
      results.set(`web.dist.${name}.${g}_raw_bytes`, v.raw, "bytes");
      results.set(`web.dist.${name}.${g}_gzip_bytes`, v.gz, "bytes");
    }
    results.set(`web.dist.${name}.html_bytes`, statSync(join(DIST, entry)).size, "bytes");
  }
}

export async function runWebSuite(ctx, results) {
  if (existsSync(DIST)) {
    try {
      distSizes(results);
    } catch (e) {
      results.skip("web.dist", e.message);
    }
  } else results.skip("web.dist", `${DIST} does not exist; run npm --prefix web run build`);

  const root = tempRoot();
  const servers = [];
  let browser = null;
  try {
    const playwright = await loadPlaywright();
    const launched = await launchBrowser(playwright);
    browser = launched.browser;
    results.set("web.browser", launched.via, "text");

    const make = async (name, loaded) => {
      const server = new Server({ exe: ctx.serverExe, dataDir: join(root, name), port: ctx.nextPort() });
      servers.push(server);
      await server.start();
      await server.lockDown(join(root, `${name}-received`));
      const session = await server.pair();
      if (loaded) await loadHistory(server, session, { texts: 2000, files: 50 });
      return { server, session };
    };
    ctx.log("web: starting servers");
    const empty = await make("empty", false);
    const loaded = await make("loaded", true);

    for (const [label, s] of [
      ["empty", empty],
      ["2000_items", loaded],
    ]) {
      for (const open of [false, true]) {
        const state = `${open ? "strip_open" : "closed"}_${label}`;
        ctx.log(`web: island ${state}`);
        try {
          await record(results, `web.island.${state}`, ctx.repeat, () => islandRun(browser, s.server, open));
        } catch (e) {
          results.skip(`web.island.${state}`, e.message);
        }
      }
      ctx.log(`web: phone ${label}`);
      try {
        await record(results, `web.phone.${label}`, ctx.repeat, () => phoneRun(browser, s.server, s.session));
      } catch (e) {
        results.skip(`web.phone.${label}`, e.message);
      }
    }
  } catch (e) {
    results.skip("web.suite", e.message);
  } finally {
    await browser?.close();
    for (const s of servers) await s.stop();
    removeTree(root);
  }
}
