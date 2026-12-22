import { createReadStream, readdirSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import {
  GIB,
  MB,
  Server,
  Socket,
  downloadHash,
  ensureFixture,
  hashFile,
  loadHistory,
  now,
  openPcSocket,
  openPhoneSocket,
  percentile,
  putFile,
  removeTree,
  sleep,
  smallBlob,
  tempRoot,
} from "./common.mjs";
import { TreeSampler } from "./sampler.mjs";

const IDLE_SECONDS = 30;
const LATENCY_N = 200;
const BURST_FILES = 200;
const HISTORY_CALLS = 50;

function findFiles(dir) {
  const found = [];
  const walk = (d) => {
    for (const e of readdirSync(d, { withFileTypes: true })) {
      const p = join(d, e.name);
      if (e.isDirectory()) walk(p);
      else if (!e.name.endsWith(".part")) found.push(p);
    }
  };
  try {
    walk(dir);
  } catch {}
  return found;
}

function clearDir(dir) {
  for (const p of findFiles(dir)) rmSync(p, { force: true });
}

async function freshServer(ctx, root, name) {
  const server = new Server({ exe: ctx.serverExe, dataDir: join(root, name), port: ctx.nextPort() });
  await server.start();
  const receiveDir = join(root, `${name}-received`);
  await server.lockDown(receiveDir);
  return { server, receiveDir };
}

async function startup(ctx, results, root) {
  const runs = [];
  for (let i = 0; i < 5; i++) {
    const server = new Server({ exe: ctx.serverExe, dataDir: join(root, `cold-${i}`), port: ctx.nextPort() });
    try {
      runs.push(await server.start());
    } finally {
      await server.stop();
    }
  }
  results.median("server.startup_ms", runs, "ms");
}

async function idle(ctx, results, root) {
  const { server } = await freshServer(ctx, root, "idle");
  const sampler = await TreeSampler.start(server.child.pid);
  try {
    await sleep(3000);
    const mark = sampler.begin();
    await sleep(IDLE_SECONDS * 1000);
    const w = await sampler.end(mark);
    results.set("server.idle_cpu_ms_per_min", w.cpuMsPerMin, "ms/min");
    results.set("server.idle_mcycles_per_min", w.mcycPerMin, "Mcycles/min");
    results.set("server.idle_private_mb", w.endPrivMB, "MB");
    results.set("server.idle_working_set_mb", w.endWsMB, "MB");
  } finally {
    sampler.stop();
    await server.stop();
  }
}

async function latency(results, server, session, phone, pc) {
  const toPhone = [];
  for (let i = 0; i < LATENCY_N; i++) {
    const marker = `pc-to-phone-${i}-end`;
    const got = phone.waitFor((t) => t.includes(marker));
    const t0 = now();
    const r = await server.post("/pc/api/text", { text: marker });
    await r.arrayBuffer();
    await got;
    toPhone.push(now() - t0);
  }
  const toPc = [];
  for (let i = 0; i < LATENCY_N; i++) {
    const marker = `phone-to-pc-${i}-end`;
    const got = pc.waitFor((t) => t.includes(marker));
    const t0 = now();
    phone.send({ type: "text", text: marker });
    await got;
    toPc.push(now() - t0);
  }
  for (const [name, xs] of [
    ["pc_to_phone", toPhone],
    ["phone_to_pc", toPc],
  ]) {
    results.set(`server.text_latency_${name}_p50_ms`, percentile(xs, 50), "ms");
    results.set(`server.text_latency_${name}_p95_ms`, percentile(xs, 95), "ms");
    results.set(`server.text_latency_${name}_max_ms`, Math.max(...xs), "ms");
  }
}

async function upload(ctx, results, server, session, sampler, receiveDir, fixture, runIndex) {
  const name = `perf-upload-${runIndex}.bin`;
  const mark = sampler.begin();
  const t0 = now();
  const res = await putFile(server, session, name, GIB, createReadStream(fixture.file, { highWaterMark: 1 * MB }));
  const seconds = (now() - t0) / 1000;
  const w = await sampler.end(mark);
  const files = findFiles(receiveDir);
  const match = files.find((f) => statSync(f).size === GIB);
  const sizeOk = Boolean(match);
  const hashOk = match ? (await hashFile(match)) === fixture.sha256 : false;
  return { res, seconds, w, files, match, sizeOk, hashOk };
}

async function uploadAndDownload(ctx, results, server, session, sampler, phone, receiveDir, fixture) {
  const mbps = [];
  const priv = [];
  const ws = [];
  const cpuPerGiB = [];
  let verified = true;
  let lastItem = null;
  for (let i = 0; i < ctx.repeat; i++) {
    clearDir(receiveDir);
    const u = await upload(ctx, results, server, session, sampler, receiveDir, fixture, i);
    mbps.push(1024 / u.seconds);
    priv.push(u.w.peakPrivMB);
    ws.push(u.w.peakWsMB);
    cpuPerGiB.push(u.w.cpuMs);
    verified = verified && u.sizeOk && u.hashOk;
    lastItem = u.res;
    if (i < ctx.repeat - 1) clearDir(receiveDir);
  }
  results.median("server.upload_1gib_mb_per_s", mbps, "MB/s");
  results.median("server.upload_peak_private_mb", priv, "MB");
  results.median("server.upload_peak_working_set_mb", ws, "MB");
  results.median("server.upload_cpu_ms_per_gib", cpuPerGiB, "ms/GiB");
  results.set("server.upload_verified_size_and_sha256", verified, "bool");

  const offered = phone.waitFor((t) => {
    if (!t.includes('"offered"')) return false;
    const m = JSON.parse(t);
    return m.type === "item" && m.item?.file?.state === "offered" ? m.item : false;
  });
  const sent = await server.post(`/pc/api/files/${lastItem.id}/send`, { all: true });
  if (sent.status !== 200) throw new Error(`forward refused: ${sent.status}`);
  const item = await offered;
  const ticketRes = await fetch(`${server.base}/api/files/${item.id}/ticket`, { method: "POST", headers: { Authorization: `Bearer ${session}` } });
  if (ticketRes.status !== 200) throw new Error(`ticket refused: ${ticketRes.status}`);
  const { url } = await ticketRes.json();

  const dMbps = [];
  const dPriv = [];
  const dWs = [];
  const dCpu = [];
  let dVerified = true;
  for (let i = 0; i < ctx.repeat; i++) {
    const mark = sampler.begin();
    const t0 = now();
    const got = await downloadHash(server, url);
    const seconds = (now() - t0) / 1000;
    const w = await sampler.end(mark);
    dMbps.push(1024 / seconds);
    dPriv.push(w.peakPrivMB);
    dWs.push(w.peakWsMB);
    dCpu.push(w.cpuMs);
    dVerified = dVerified && got.bytes === GIB && got.sha256 === fixture.sha256;
  }
  results.median("server.download_1gib_mb_per_s", dMbps, "MB/s");
  results.median("server.download_peak_private_mb", dPriv, "MB");
  results.median("server.download_peak_working_set_mb", dWs, "MB");
  results.median("server.download_cpu_ms_per_gib", dCpu, "ms/GiB");
  results.set("server.download_verified_size_and_sha256", dVerified, "bool");
  clearDir(receiveDir);
}

async function burst(ctx, results, server, session, receiveDir) {
  const seq = [];
  const par = [];
  let serial = 0;
  for (let r = 0; r < ctx.repeat; r++) {
    for (const [concurrency, out] of [
      [1, seq],
      [4, par],
    ]) {
      const base = serial;
      serial += BURST_FILES;
      let next = 0;
      const t0 = now();
      await Promise.all(
        Array.from({ length: concurrency }, async () => {
          while (next < BURST_FILES) {
            const i = next++;
            const blob = smallBlob(base + i);
            await putFile(server, session, `burst-${base + i}.bin`, blob.length, blob);
          }
        }),
      );
      out.push(BURST_FILES / ((now() - t0) / 1000));
    }
    clearDir(receiveDir);
  }
  results.median("server.burst_64kib_x200_sequential_files_per_s", seq, "files/s");
  results.median("server.burst_64kib_x200_concurrency4_files_per_s", par, "files/s");
}

async function calls(path, n) {
  const times = [];
  let bytes = 0;
  for (let i = 0; i < n; i++) {
    const t0 = now();
    const r = await path();
    const buf = await r.arrayBuffer();
    times.push(now() - t0);
    bytes = buf.byteLength;
  }
  return { p50: percentile(times, 50), p95: percentile(times, 95), bytes };
}

async function history(ctx, results, root) {
  const { server, receiveDir } = await freshServer(ctx, root, "history");
  const session = await server.pair();
  const sampler = await TreeSampler.start(server.child.pid);
  try {
    await loadHistory(server, session, { texts: 2000, files: 50 });
    const state = await calls(() => server.get("/pc/api/state"), HISTORY_CALLS);
    results.set("server.history_state_p50_ms", state.p50, "ms");
    results.set("server.history_state_p95_ms", state.p95, "ms");
    results.set("server.history_state_bytes", state.bytes, "bytes");
    const items = await calls(() => server.get("/pc/api/items?limit=100"), HISTORY_CALLS);
    results.set("server.history_items_page100_p50_ms", items.p50, "ms");
    results.set("server.history_items_page100_p95_ms", items.p95, "ms");
    results.set("server.history_items_page100_bytes", items.bytes, "bytes");

    const connect = [];
    let historyBytes = 0;
    for (let i = 0; i < HISTORY_CALLS; i++) {
      const t0 = now();
      const s = new Socket(`ws://127.0.0.1:${server.port}/api/ws`, { Origin: server.base });
      await s.opened;
      const got = s.waitFor((t) => (t.includes('"type":"history"') ? t : false));
      s.send({ type: "auth", token: session });
      const text = await got;
      connect.push(now() - t0);
      historyBytes = Buffer.byteLength(text);
      s.close();
    }
    results.set("server.history_phone_ws_history_p50_ms", percentile(connect, 50), "ms");
    results.set("server.history_phone_ws_history_p95_ms", percentile(connect, 95), "ms");
    results.set("server.history_phone_ws_history_bytes", historyBytes, "bytes");
    await sleep(500);
    const mem = await sampler.end(sampler.begin());
    results.set("server.history_private_mb_after", mem.endPrivMB, "MB");
    results.set("server.history_working_set_mb_after", mem.endWsMB, "MB");

    const phone = await openPhoneSocket(server, session);
    const pc = await openPcSocket(server);
    await sleep(3000);
    const mark = sampler.begin();
    await sleep(IDLE_SECONDS * 1000);
    const w = await sampler.end(mark);
    results.set("server.idle_after_load_cpu_ms_per_min", w.cpuMsPerMin, "ms/min");
    results.set("server.idle_after_load_mcycles_per_min", w.mcycPerMin, "Mcycles/min");
    results.set("server.idle_after_load_private_mb", w.endPrivMB, "MB");
    phone.close();
    pc.close();
  } finally {
    sampler.stop();
    await server.stop();
  }

  const restarts = [];
  for (let i = 0; i < ctx.repeat; i++) {
    const again = new Server({ exe: ctx.serverExe, dataDir: server.dataDir, port: ctx.nextPort() });
    try {
      restarts.push(await again.start());
    } finally {
      await again.stop();
    }
  }
  results.median("server.restart_startup_ms_2050_items", restarts, "ms");
  clearDir(receiveDir);
}

export async function runServerSuite(ctx, results) {
  const root = tempRoot();
  try {
    ctx.log("server: startup");
    await startup(ctx, results, root);
    ctx.log("server: idle");
    await idle(ctx, results, root);

    ctx.log("server: fixture");
    const fixture = await ensureFixture(ctx.cacheDir);
    results.set("server.fixture", `${fixture.file} (${fixture.reused ? "reused" : "created"})`, "path");

    const { server, receiveDir } = await freshServer(ctx, root, "main");
    const session = await server.pair();
    const sampler = await TreeSampler.start(server.child.pid);
    const phone = await openPhoneSocket(server, session);
    const pc = await openPcSocket(server);
    try {
      ctx.log("server: text latency");
      await latency(results, server, session, phone, pc);
      ctx.log("server: upload and download");
      await uploadAndDownload(ctx, results, server, session, sampler, phone, receiveDir, fixture);
      ctx.log("server: small-file burst");
      await burst(ctx, results, server, session, receiveDir);
    } finally {
      phone.close();
      pc.close();
      sampler.stop();
      await server.stop();
    }
    ctx.log("server: history");
    await history(ctx, results, root);
  } finally {
    removeTree(root);
  }
}
