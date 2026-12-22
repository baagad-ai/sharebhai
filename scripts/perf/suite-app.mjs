import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { basename, join } from "node:path";
import {
  HOST,
  LIVE,
  MB,
  PERF_IDENTIFIER,
  Server,
  commandLines,
  killTree,
  registryLeftovers,
  removeTree,
  roleOf,
  sleep,
  tempRoot,
  waitExit,
} from "./common.mjs";
import { TreeSampler, watchApp } from "./sampler.mjs";

const SETTLE_SECONDS = 20;
const IDLE_SECONDS = 60;
const ISLAND_TITLE = "sharebhai island";
const DEBUG_PORT_OFFSET = 40;

function appEnv(ctx, dataDir, debugPort) {
  const env = {
    ...process.env,
    SHAREBHAI_BIND: HOST,
    SHAREBHAI_PORT_BASE: String(ctx.appPortBase),
    SHAREBHAI_DATA_DIR: dataDir,
    RUST_LOG: "error",
  };
  if (debugPort) env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = `--remote-debugging-port=${debugPort}`;
  return env;
}

async function cleanRegistry(ctx, exe, dataDir, note) {
  let left = registryLeftovers();
  if (left.length) {
    note.push(`after run: found ${left.join(", ")}; ran the app's own --unregister-menu`);
    await new Promise((resolve) => {
      const c = spawn(exe, ["--unregister-menu"], { env: appEnv(ctx, dataDir), stdio: "ignore", windowsHide: true });
      c.once("exit", resolve);
      c.once("error", resolve);
    });
    left = registryLeftovers();
  }
  return left;
}

async function cdpShapeTime(debugPort, t0, timeoutMs) {
  const deadline = Date.now() + timeoutMs;
  let wsUrl = null;
  while (Date.now() < deadline && !wsUrl) {
    try {
      const list = await (await fetch(`http://${HOST}:${debugPort}/json/list`)).json();
      wsUrl = list.find((t) => t.type === "page" && t.url.includes("/island"))?.webSocketDebuggerUrl ?? null;
    } catch {}
    if (!wsUrl) await sleep(40);
  }
  if (!wsUrl) return null;
  const ws = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve, { once: true });
    ws.addEventListener("error", reject, { once: true });
  });
  let id = 0;
  const pending = new Map();
  ws.addEventListener("message", (e) => {
    const m = JSON.parse(e.data);
    pending.get(m.id)?.(m);
    pending.delete(m.id);
  });
  const evaluate = (expression) =>
    new Promise((resolve) => {
      const n = ++id;
      pending.set(n, resolve);
      ws.send(JSON.stringify({ id: n, method: "Runtime.evaluate", params: { expression, returnByValue: true } }));
    });
  let result = null;
  while (Date.now() < deadline && result === null) {
    const r = await evaluate(
      "JSON.stringify({o: performance.timeOrigin, e: performance.getEntriesByType('resource').filter(x => x.name.includes('island/shape')).map(x => x.startTime)})",
    );
    const v = r.result?.result?.value;
    if (v) {
      const { o, e } = JSON.parse(v);
      if (e.length) result = o + e[0] - t0;
    }
    if (result === null) await sleep(40);
  }
  ws.close();
  return result;
}

const NATIVE = process.env.SHAREBHAI_NATIVE_ISLAND === "1";

async function launch(ctx, exe, dataDir, debugPort) {
  const watcher = watchApp({ image: basename(exe), port: ctx.appPortBase, title: ISLAND_TITLE, timeoutMs: 40000 });
  await watcher.ready;
  const t0 = Date.now();
  const env = appEnv(ctx, dataDir, debugPort);
  if (NATIVE) env.RUST_LOG = "sharebhai=info";
  const child = spawn(exe, [], { env, stdio: NATIVE ? ["ignore", "pipe", "pipe"] : "ignore", windowsHide: false });
  child.once("error", () => {});
  LIVE.add(child.pid);
  const run = { child, watcher, t0, log: "" };
  if (NATIVE) {
    const take = (d) => (run.log += stripAnsi(String(d)));
    child.stdout.on("data", take);
    child.stderr.on("data", take);
  }
  return run;
}

async function quit(run) {
  run.watcher.stop();
  if (run.child.exitCode === null) {
    killTree(run.child.pid);
    LIVE.delete(run.child.pid);
    await waitExit(run.child, 8000);
  }
}

const LIFECYCLE_NAMES = [
  "app.panel_rest_processes",
  "app.panel_rest_private_mb",
  "app.panel_open_processes",
  "app.panel_open_private_mb",
  "app.panel_grace_processes",
  "app.panel_grace_private_mb",
  "app.panel_after_close_processes",
  "app.panel_after_close_private_mb",
  "app.panel_open_cold_ms",
  "app.panel_open_after_teardown_ms",
  "app.panel_reopen_in_grace_ms",
  "app.panel_group_gone_after_leave_ms",
];

async function removePerfAppFolder() {
  const local = process.env.LOCALAPPDATA;
  if (!local) return;
  for (let i = 0; i < 30; i++) {
    try {
      removeTree(join(local, PERF_IDENTIFIER));
      return;
    } catch (e) {
      if (i === 29) throw e;
      await sleep(1000);
    }
  }
}

const stripAnsi = (s) => s.replace(/\x1b\[[0-9;]*m/g, "");

async function findPort(base) {
  const deadline = Date.now() + 30000;
  while (Date.now() < deadline) {
    for (let p = base; p < base + 14; p++) {
      try {
        const r = await fetch(`http://${HOST}:${p}/pc/api/state`, { signal: AbortSignal.timeout(500) });
        if (r.ok) return p;
      } catch {}
    }
    await sleep(250);
  }
  return null;
}

async function untilTreeAtMost(sampler, count, since, timeoutMs) {
  while (Date.now() - since < timeoutMs) {
    if (sampler.latest.n <= count) return Date.now() - since;
    await sleep(250);
  }
  return null;
}

async function lifecycleRun(ctx, exe, dataDir) {
  const watcher = watchApp({ image: basename(exe), port: ctx.appPortBase, title: ISLAND_TITLE, timeoutMs: 40000 });
  await watcher.ready;
  let log = "";
  const child = spawn(exe, [], { env: { ...appEnv(ctx, dataDir, 0), RUST_LOG: "sharebhai=info" }, stdio: ["ignore", "pipe", "pipe"], windowsHide: false });
  child.once("error", () => {});
  child.stdout.on("data", (d) => (log += stripAnsi(String(d))));
  child.stderr.on("data", (d) => (log += stripAnsi(String(d))));
  LIVE.add(child.pid);
  const run = { child, watcher };
  let sampler = null;
  const waitLog = async (re, from, ms) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      const m = log.slice(from).match(re);
      if (m) return m;
      await sleep(40);
    }
    return null;
  };
  try {
    await watcher.done;
    const port = await findPort(ctx.appPortBase);
    if (!port) throw new Error("the app server never answered");
    const post = (body) =>
      fetch(`http://${HOST}:${port}/pc/api/island/web`, { method: "POST", headers: { "X-PS": "1", "Content-Type": "application/json" }, body: JSON.stringify(body) });
    sampler = await TreeSampler.start(child.pid);
    await sleep(8000);
    if (/the panel was shown/.test(log)) {
      await post({ event: "leave", to: "rest" });
      await waitLog(/browser process group has exited/, 0, 60000);
    }
    await sleep(3000);
    const rest = sampler.latest;
    let mark = log.length;
    await post({ event: "open", surface: { kind: "panel" } });
    const cold = await waitLog(/the panel was shown (\d+) ms/, mark, 45000);
    await sleep(3000);
    const open = sampler.latest;
    await post({ event: "leave", to: "strip" });
    await sleep(3000);
    const grace = sampler.latest;
    mark = log.length;
    await post({ event: "open", surface: { kind: "panel" } });
    const reopen = await waitLog(/the panel was shown (\d+) ms/, mark, 10000);
    await sleep(1500);
    await post({ event: "leave", to: "rest" });
    const tClose = Date.now();
    const goneMs = await untilTreeAtMost(sampler, rest.n, tClose, 60000);
    await sleep(Math.max(0, 35000 - (Date.now() - tClose)));
    const after = sampler.latest;
    mark = log.length;
    await post({ event: "open", surface: { kind: "panel" } });
    const again = await waitLog(/the panel was shown (\d+) ms/, mark, 45000);
    await sleep(1500);
    await post({ event: "leave", to: "rest" });
    await untilTreeAtMost(sampler, rest.n, Date.now(), 60000);
    return { rest, open, grace, after, againMs: again ? Number(again[1]) : null, coldMs: cold ? Number(cold[1]) : null, reopenMs: reopen ? Number(reopen[1]) : null, goneMs };
  } finally {
    sampler?.stop();
    await quit(run);
  }
}

async function runLifecycle(ctx, exe, dataDir, results) {
  const runs = [];
  for (let i = 0; i < 5; i++) {
    ctx.log(`app: panel lifecycle run ${i + 1} of 5`);
    if (i === 0) await removePerfAppFolder();
    try {
      runs.push(await lifecycleRun(ctx, exe, dataDir));
    } catch (e) {
      ctx.log(`app: panel lifecycle run ${i + 1} failed: ${e.message}`);
    }
    await sleep(1500);
  }
  if (!runs.length) return LIFECYCLE_NAMES.forEach((n) => results.skip(n, "no lifecycle run finished"));
  const pick = (f) => runs.map(f).filter((x) => x !== null && x !== undefined);
  const set = (name, xs, unit) => (xs.length ? results.median(name, xs, unit) : results.skip(name, "not seen in any run"));
  for (const [key, field] of [["rest", "rest"], ["open", "open"], ["grace", "grace"], ["after_close", "after"]]) {
    set(`app.panel_${key}_processes`, pick((r) => r[field].n), "processes");
    set(`app.panel_${key}_private_mb`, pick((r) => r[field].priv / MB), "MB");
  }
  set("app.panel_open_cold_ms", pick((r) => r.coldMs), "ms");
  set("app.panel_open_after_teardown_ms", pick((r) => r.againMs), "ms");
  set("app.panel_reopen_in_grace_ms", pick((r) => r.reopenMs), "ms");
  set("app.panel_group_gone_after_leave_ms", pick((r) => r.goneMs), "ms");
}

export async function runAppSuite(ctx, results) {
  const exe = ctx.appExe;
  const names = [
    "app.startup_window_ms",
    "app.startup_first_page_connection_ms",
    "app.startup_first_shape_post_ms",
    "app.startup_first_native_shape_ms",
    "app.settled_process_count",
    "app.settled_private_mb",
    "app.settled_working_set_mb",
    "app.idle_cpu_ms_per_min",
    "app.idle_mcycles_per_min",
    "app.rest_private_mb",
    "app.rest_working_set_mb",
    ...LIFECYCLE_NAMES,
  ];
  const skipAll = (why) => names.forEach((n) => results.skip(n, why));

  let bytes;
  try {
    bytes = readFileSync(exe);
  } catch (e) {
    return skipAll(`app executable not found: ${exe}`);
  }
  if (!bytes.includes(Buffer.from(PERF_IDENTIFIER))) {
    return skipAll(`${basename(exe)} was not built with identifier ${PERF_IDENTIFIER}; refusing to run it so the real sharebhai is never touched (see README, "Build the perf copy of the app")`);
  }
  const before = registryLeftovers();
  if (before.length) return skipAll(`registry or Send to already holds the test verb (${before.join(", ")}); refusing to run so another test copy's entries are never removed`);

  const root = tempRoot();
  const dataDir = join(root, "data");
  const receiveDir = join(root, "received");
  const notes = [];
  await removePerfAppFolder();
  try {
    ctx.log("app: seed settings");
    const seed = new Server({ exe: ctx.serverExe, dataDir, port: ctx.nextPort() });
    try {
      await seed.start();
      await seed.lockDown(receiveDir);
    } finally {
      await seed.stop();
    }

    ctx.log("app: warm-up launch");
    const warm = await launch(ctx, exe, dataDir, 0);
    await warm.watcher.done;
    await sleep(3000);
    await quit(warm);

    const windowMs = [];
    const connMs = [];
    const shapeMs = [];
    const nativeShapeMs = [];
    for (let i = 0; i < ctx.repeat; i++) {
      ctx.log(`app: startup run ${i + 1}`);
      const debugPort = ctx.appPortBase + DEBUG_PORT_OFFSET;
      const run = await launch(ctx, exe, dataDir, debugPort);
      const shape = cdpShapeTime(debugPort, run.t0, 20000).catch(() => null);
      await run.watcher.done;
      const s = await shape;
      if (run.watcher.events.window) windowMs.push(run.watcher.events.window.t - run.t0);
      if (run.watcher.events.conn) connMs.push(run.watcher.events.conn.t - run.t0);
      if (s !== null) shapeMs.push(s);
      const first = run.log.match(/first pill, built from the core facts, (\d+) ms after process start/);
      if (first) nativeShapeMs.push(Number(first[1]));
      await quit(run);
      await sleep(1000);
    }
    if (windowMs.length) results.median("app.startup_window_ms", windowMs, "ms");
    else results.skip("app.startup_window_ms", "the island window never appeared");
    if (connMs.length) results.median("app.startup_first_page_connection_ms", connMs, "ms");
    else results.skip("app.startup_first_page_connection_ms", "no WebView2 connection to the local server was seen");
    if (shapeMs.length) results.median("app.startup_first_shape_post_ms", shapeMs, "ms");
    else results.skip("app.startup_first_shape_post_ms", NATIVE ? "the native island has no web page, so there is no shape POST" : "the WebView2 debug port was not reachable, so the first shape POST could not be timed");
    if (nativeShapeMs.length) results.median("app.startup_first_native_shape_ms", nativeShapeMs, "ms");
    else results.skip("app.startup_first_native_shape_ms", NATIVE ? "the log never showed the first native pill" : "only the native island logs this");

    ctx.log("app: settle and idle");
    const run = await launch(ctx, exe, dataDir, 0);
    let sampler = null;
    try {
      await run.watcher.done;
      if (!run.watcher.events.window) throw new Error("the island window never appeared");
      sampler = await TreeSampler.start(run.child.pid);
      await sleep(SETTLE_SECONDS * 1000);
      const settle = sampler.latest;
      const mark = sampler.begin();
      await sleep((IDLE_SECONDS * 1000) / 2);
      const names2 = new Map(sampler.latest.procs.map((p) => [p.pid, p.name]));
      const cmds = commandLines([...names2.keys()]);
      await sleep((IDLE_SECONDS * 1000) / 2);
      const w = await sampler.end(mark);
      results.set("app.settled_process_count", settle.n, "processes");
      results.set("app.settled_private_mb", settle.priv / MB, "MB");
      results.set("app.settled_working_set_mb", settle.ws / MB, "MB");
      results.set("app.settled_peak_private_mb_during_idle", w.peakPrivMB, "MB");
      results.set("app.idle_cpu_ms_per_min", w.cpuMsPerMin, "ms/min");
      results.set("app.idle_mcycles_per_min", w.mcycPerMin, "Mcycles/min");
      results.set("app.rest_private_mb", w.endPrivMB, "MB");
      results.set("app.rest_working_set_mb", w.endWsMB, "MB");

      const roles = new Map();
      for (const p of w.perPid) {
        const name = names2.get(p.pid) ?? p.name;
        const role = roleOf(name, cmds.get(p.pid));
        const r = roles.get(role) ?? { processes: 0, privateMB: 0, workingSetMB: 0, cpuMsPerMin: 0, mcycPerMin: 0 };
        if (p.priv !== undefined) {
          r.processes += 1;
          r.privateMB += p.priv / MB;
          r.workingSetMB += p.ws / MB;
        }
        r.cpuMsPerMin += (p.cpuMs / w.seconds) * 60;
        r.mcycPerMin += (p.mcyc / w.seconds) * 60;
        roles.set(role, r);
      }
      const split = Object.fromEntries([...roles].map(([k, v]) => [k, { processes: v.processes, privateMB: Math.round(v.privateMB * 10) / 10, workingSetMB: Math.round(v.workingSetMB * 10) / 10, cpuMsPerMin: Math.round(v.cpuMsPerMin), mcycPerMin: Math.round(v.mcycPerMin) }]));
      results.set("app.idle_split_by_process", split, "object");
    } finally {
      sampler?.stop();
      await quit(run);
    }
    await sleep(1500);

    await runLifecycle(ctx, exe, dataDir, results);

    const left = await cleanRegistry(ctx, exe, dataDir, notes);
    results.set("app.registry_clean_after_runs", left.length === 0, "bool");
    if (notes.length) results.set("app.registry_notes", notes.join("; "), "text");
    if (left.length) throw new Error(`registry still holds: ${left.join(", ")}`);
  } finally {
    await sleep(500);
    removeTree(root);
    await removePerfAppFolder();
  }
}
