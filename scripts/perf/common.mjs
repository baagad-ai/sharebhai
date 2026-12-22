import { spawn, execFileSync } from "node:child_process";
import { createCipheriv, createHash } from "node:crypto";
import { createReadStream, createWriteStream, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import http from "node:http";
import os from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const HERE = dirname(fileURLToPath(import.meta.url));
export const REPO = resolve(HERE, "../..");
export const MB = 1024 * 1024;
export const GIB = 1024 * MB;
export const HOST = "127.0.0.1";
export const PERF_IDENTIFIER = "dev.sharebhai.perf";
export const PERF_VERB = "sharebhai-dev";

export const LIVE = new Set();

export function killLive() {
  for (const pid of LIVE) killTree(pid);
  LIVE.clear();
}

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export const now = () => performance.now();

export function median(xs) {
  const v = xs.filter((x) => x !== null && x !== undefined).sort((a, b) => a - b);
  if (!v.length) return null;
  const m = v.length >> 1;
  return v.length % 2 ? v[m] : (v[m - 1] + v[m]) / 2;
}

export function percentile(xs, p) {
  const v = [...xs].sort((a, b) => a - b);
  if (!v.length) return null;
  return v[Math.min(v.length - 1, Math.ceil((p / 100) * v.length) - 1)];
}

export const round = (x, d = 1) => (x === null || x === undefined ? x : Math.round(x * 10 ** d) / 10 ** d);

export class Results {
  constructor() {
    this.metrics = {};
    this.notMeasured = {};
  }

  set(name, value, unit, runs) {
    const entry = { value: typeof value === "number" ? round(value, 2) : value, unit };
    if (runs) entry.runs = runs.map((r) => (typeof r === "number" ? round(r, 2) : r));
    this.metrics[name] = entry;
  }

  skip(name, reason) {
    this.metrics[name] = { value: null, unit: null };
    this.notMeasured[name] = reason;
  }

  median(name, runs, unit) {
    this.set(name, median(runs), unit, runs);
  }
}

export function tempRoot() {
  const dir = join(os.tmpdir(), `sharebhai-perf-${process.pid}-${Date.now().toString(36)}`);
  mkdirSync(dir, { recursive: true });
  return dir;
}

export function removeTree(dir) {
  rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}

export function killTree(pid) {
  try {
    execFileSync("taskkill.exe", ["/PID", String(pid), "/T", "/F"], { stdio: "ignore" });
  } catch {}
}

export function runPowershell(script) {
  return execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], { encoding: "utf8" }).trim();
}

export function machineInfo(paths) {
  const cpus = os.cpus();
  let build = os.release();
  try {
    build = runPowershell("(Get-CimInstance Win32_OperatingSystem | ForEach-Object { $_.Caption + ' ' + $_.Version })");
  } catch {}
  const git = (args) => {
    try {
      return execFileSync("git", args, { cwd: REPO, encoding: "utf8" }).trim();
    } catch {
      return null;
    }
  };
  const sizes = {};
  for (const [k, p] of Object.entries(paths)) sizes[k] = existsSync(p) ? statSync(p).size : null;
  return {
    cpuModel: cpus[0]?.model.trim(),
    logicalCores: cpus.length,
    ramGB: round(os.totalmem() / GIB, 1),
    os: build,
    node: process.version,
    gitSha: git(["rev-parse", "HEAD"]),
    gitBranch: git(["branch", "--show-current"]),
    sourceDirty: (git(["status", "--porcelain", "--", "src", "app", "web/src", "Cargo.toml", "Cargo.lock"]) ?? "") !== "",
    binaryBytes: sizes,
  };
}

export function waitExit(child, ms) {
  return new Promise((resolve) => {
    if (child.exitCode !== null) return resolve(true);
    const t = setTimeout(() => resolve(false), ms);
    child.once("exit", () => {
      clearTimeout(t);
      resolve(true);
    });
  });
}

export async function stopChild(child) {
  if (!child || child.exitCode !== null) return;
  killTree(child.pid);
  LIVE.delete(child.pid);
  await waitExit(child, 5000);
}

export class Server {
  constructor(opts) {
    this.exe = opts.exe;
    this.dataDir = opts.dataDir;
    this.port = opts.port;
    this.child = null;
    this.startMs = null;
  }

  get base() {
    return `http://${HOST}:${this.port}`;
  }

  async start() {
    const env = { ...process.env, SHAREBHAI_BIND: HOST, SHAREBHAI_DATA_DIR: this.dataDir, RUST_LOG: "error" };
    const t0 = now();
    this.child = spawn(this.exe, ["--port", String(this.port), "--no-open"], { env, stdio: "ignore", windowsHide: true });
    this.child.once("error", () => {});
    LIVE.add(this.child.pid);
    const deadline = t0 + 30000;
    while (now() < deadline) {
      if (this.child.exitCode !== null) throw new Error(`server exited early with code ${this.child.exitCode}`);
      try {
        const r = await fetch(`${this.base}/api/health`);
        if (r.status === 200) {
          this.startMs = now() - t0;
          await r.arrayBuffer();
          return this.startMs;
        }
      } catch {}
      await sleep(5);
    }
    throw new Error("server did not answer /api/health within 30 s");
  }

  async stop() {
    await stopChild(this.child);
  }

  post(path, body) {
    return fetch(this.base + path, {
      method: "POST",
      headers: { "X-PS": "1", "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  }

  get(path) {
    return fetch(this.base + path);
  }

  async state() {
    return (await this.get("/pc/api/state")).json();
  }

  async lockDown(receiveDir) {
    const r = await this.post("/pc/api/settings", {
      phoneClipboardToPc: false,
      pcClipboardPush: false,
      explorerMenu: false,
      startWithWindows: false,
      setupDone: true,
      retentionCount: 5000,
      ...(receiveDir ? { receiveDir } : {}),
    });
    if (r.status !== 200) throw new Error(`settings refused: ${r.status} ${await r.text()}`);
    const s = await r.json();
    if (s.pcClipboardPush !== false || s.phoneClipboardToPc !== false) throw new Error("clipboard settings did not turn off");
    return s;
  }

  async pair(name = "perf phone") {
    const st = await this.state();
    const token = st.pairUrl.split("#t=")[1];
    const r = await fetch(`${this.base}/api/pair`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token, deviceName: name }),
    });
    if (r.status !== 200) throw new Error(`pair refused: ${r.status}`);
    const { requestId } = await r.json();
    const ok = await this.post(`/pc/api/pairing/${requestId}/approve`);
    if (ok.status !== 204) throw new Error(`approve refused: ${ok.status}`);
    for (let i = 0; i < 40; i++) {
      const p = await (await fetch(`${this.base}/api/pair/${requestId}`)).json();
      if (p.sessionToken) return p.sessionToken;
      await sleep(50);
    }
    throw new Error("no session token");
  }
}

export class Socket {
  constructor(url, headers) {
    this.ws = new WebSocket(url, { headers });
    this.listeners = [];
    this.opened = new Promise((resolve, reject) => {
      this.ws.addEventListener("open", () => resolve(), { once: true });
      this.ws.addEventListener("error", () => reject(new Error(`websocket failed: ${url}`)), { once: true });
    });
    this.ws.addEventListener("message", (e) => {
      const text = typeof e.data === "string" ? e.data : "";
      for (const l of [...this.listeners]) l(text);
    });
  }

  send(obj) {
    this.ws.send(JSON.stringify(obj));
  }

  waitFor(test, ms = 10000) {
    return new Promise((resolve, reject) => {
      const t = setTimeout(() => {
        this.listeners = this.listeners.filter((l) => l !== fn);
        reject(new Error("timed out waiting for a websocket message"));
      }, ms);
      const fn = (text) => {
        const hit = test(text);
        if (hit) {
          clearTimeout(t);
          this.listeners = this.listeners.filter((l) => l !== fn);
          resolve(hit === true ? text : hit);
        }
      };
      this.listeners.push(fn);
    });
  }

  close() {
    try {
      this.ws.close();
    } catch {}
  }
}

export async function openPhoneSocket(server, session) {
  const s = new Socket(`ws://${HOST}:${server.port}/api/ws`, { Origin: server.base });
  await s.opened;
  const ready = s.waitFor((t) => t.includes('"type":"ready"'));
  s.send({ type: "auth", token: session });
  await ready;
  return s;
}

export async function openPcSocket(server) {
  const s = new Socket(`ws://${HOST}:${server.port}/pc/api/ws`, { Origin: server.base });
  const first = s.waitFor((t) => t.includes('"type":"state"'));
  await s.opened;
  await first;
  return s;
}

const agent = new http.Agent({ keepAlive: true, maxSockets: 16 });

export function putFile(server, session, name, size, body) {
  return new Promise((resolve, reject) => {
    const req = http.request(
      {
        host: HOST,
        port: server.port,
        method: "PUT",
        path: `/api/upload?name=${encodeURIComponent(name)}`,
        agent,
        headers: { Authorization: `Bearer ${session}`, "Content-Length": size },
      },
      (res) => {
        const chunks = [];
        res.on("data", (c) => chunks.push(c));
        res.on("end", () => {
          const text = Buffer.concat(chunks).toString();
          if (res.statusCode >= 200 && res.statusCode < 300) resolve(JSON.parse(text));
          else reject(new Error(`upload ${res.statusCode}: ${text}`));
        });
      },
    );
    req.on("error", reject);
    if (Buffer.isBuffer(body)) req.end(body);
    else {
      body.on("error", reject);
      body.pipe(req);
    }
  });
}

export function downloadHash(server, urlPath) {
  return new Promise((resolve, reject) => {
    const hash = createHash("sha256");
    let bytes = 0;
    http
      .get({ host: HOST, port: server.port, path: urlPath, agent: false }, (res) => {
        if (res.statusCode !== 200) {
          res.resume();
          return reject(new Error(`download ${res.statusCode}`));
        }
        res.on("data", (c) => {
          bytes += c.length;
          hash.update(c);
        });
        res.on("end", () => resolve({ bytes, sha256: hash.digest("hex") }));
        res.on("error", reject);
      })
      .on("error", reject);
  });
}

export function hashFile(path) {
  return new Promise((resolve, reject) => {
    const h = createHash("sha256");
    createReadStream(path, { highWaterMark: 4 * MB })
      .on("data", (c) => h.update(c))
      .on("end", () => resolve(h.digest("hex")))
      .on("error", reject);
  });
}

const FIXTURE_KEY = Buffer.from("sharebhai-perf-1");
const FIXTURE_IV = Buffer.alloc(16, 7);

export function smallBlob(index, bytes = 64 * 1024) {
  const iv = Buffer.from(FIXTURE_IV);
  iv.writeUInt32BE((index + 1) >>> 0, 12);
  return createCipheriv("aes-128-ctr", FIXTURE_KEY, iv).update(Buffer.alloc(bytes));
}

export async function ensureFixture(cacheDir, bytes = GIB) {
  mkdirSync(cacheDir, { recursive: true });
  const file = join(cacheDir, `fixture-${bytes}.bin`);
  const meta = `${file}.sha256`;
  if (existsSync(file) && existsSync(meta) && statSync(file).size === bytes) {
    return { file, sha256: readFileSync(meta, "utf8").trim(), reused: true };
  }
  const hash = createHash("sha256");
  const out = createWriteStream(file);
  const block = 8 * MB;
  const cipher = createCipheriv("aes-128-ctr", FIXTURE_KEY, FIXTURE_IV);
  const zeros = Buffer.alloc(block);
  for (let done = 0; done < bytes; done += block) {
    const chunk = cipher.update(zeros).subarray(0, Math.min(block, bytes - done));
    hash.update(chunk);
    if (!out.write(chunk)) await new Promise((r) => out.once("drain", r));
  }
  await new Promise((r) => out.end(r));
  const sha256 = hash.digest("hex");
  writeFileSync(meta, sha256);
  return { file, sha256, reused: false };
}

export function receivedFiles(dir) {
  try {
    return readdirSync(dir).filter((n) => !n.endsWith(".part"));
  } catch {
    return [];
  }
}

export async function loadHistory(server, session, { texts = 2000, files = 50 } = {}) {
  for (let i = 0; i < texts; i++) {
    const r = await server.post("/pc/api/text", { text: `history item ${i} ${"lorem ipsum dolor sit amet ".repeat(1 + (i % 4))}` });
    if (r.status !== 200) throw new Error(`text refused: ${r.status}`);
    await r.arrayBuffer();
  }
  for (let i = 0; i < files; i++) {
    const blob = smallBlob(10_000 + i);
    await putFile(server, session, `history-${i}.bin`, blob.length, blob);
  }
}

export function registryLeftovers() {
  const script = `
$found = @()
$run = Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -ErrorAction SilentlyContinue
if ($run -and $run.PSObject.Properties.Name -contains '${PERF_VERB}') { $found += 'Run value ${PERF_VERB}' }
if (Test-Path -LiteralPath 'HKCU:\\Software\\Classes\\*\\shell\\${PERF_VERB}') { $found += 'Classes shell key ${PERF_VERB}' }
$sendto = Join-Path ([Environment]::GetFolderPath('SendTo')) 'sharebhai (test).lnk'
if (Test-Path -LiteralPath $sendto) { $found += 'SendTo sharebhai (test).lnk' }
$deep = & reg.exe query 'HKCU\\Software' /s /f '${PERF_IDENTIFIER}' 2>$null | Select-String -SimpleMatch '${PERF_IDENTIFIER}'
if ($deep) { $found += 'registry text ${PERF_IDENTIFIER}' }
$found -join '|'
`;
  const out = runPowershell(script);
  return out ? out.split("|") : [];
}

export function commandLines(pids) {
  if (!pids.length) return new Map();
  const filter = pids.map((p) => `ProcessId=${p}`).join(" OR ");
  const out = runPowershell(`Get-CimInstance Win32_Process -Filter '${filter}' | ForEach-Object { "$($_.ProcessId)\`t$($_.CommandLine)" }`);
  const map = new Map();
  for (const line of out.split(/\r?\n/)) {
    const i = line.indexOf("\t");
    if (i > 0) map.set(Number(line.slice(0, i)), line.slice(i + 1));
  }
  return map;
}

export function roleOf(name, cmd) {
  if (!/msedgewebview2/i.test(name)) return "rust process";
  const type = /--type=([\w-]+)/.exec(cmd ?? "")?.[1];
  if (!type) return "webview2 browser";
  if (type === "utility") {
    const sub = /--utility-sub-type=([\w.]+)/.exec(cmd ?? "")?.[1] ?? "";
    return /network/i.test(sub) ? "webview2 utility (network)" : "webview2 utility (other)";
  }
  if (type === "gpu-process") return "webview2 gpu";
  if (type === "renderer") return "webview2 renderer";
  return `webview2 ${type}`;
}
