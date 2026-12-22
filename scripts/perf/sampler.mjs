import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const HERE = dirname(fileURLToPath(import.meta.url));
const PROBE = join(HERE, "probe.ps1");
const MB = 1024 * 1024;

function powershell(args) {
  return spawn("powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", PROBE, ...args], {
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
  });
}

export class TreeSampler {
  constructor(rootPid, child) {
    this.rootPid = rootPid;
    this.child = child;
    this.latest = null;
    this.lastCpu = new Map();
    this.lastCyc = new Map();
    this.names = new Map();
    this.waiters = [];
    this.samples = [];
  }

  static async start(rootPid, intervalMs = 250) {
    const child = powershell(["-Mode", "tree", "-TargetPid", String(rootPid), "-ParentPid", String(process.pid), "-IntervalMs", String(intervalMs)]);
    const s = new TreeSampler(rootPid, child);
    let stderr = "";
    child.stderr.on("data", (d) => (stderr += d));
    createInterface({ input: child.stdout }).on("line", (line) => s.#take(line));
    const first = await Promise.race([
      s.next(),
      new Promise((r) => setTimeout(() => r(null), 20000)),
    ]);
    if (!first) {
      child.kill();
      throw new Error(`sampler did not start: ${stderr.trim().slice(0, 300)}`);
    }
    return s;
  }

  #take(line) {
    let m;
    try {
      m = JSON.parse(line);
    } catch {
      return;
    }
    const procs = m.p.filter(([, name]) => name.toLowerCase() !== "conhost.exe").map(([pid, name, ws, priv, cpu, cyc]) => ({ pid, name, ws, priv, cpu, cyc: cyc ?? 0 }));
    for (const p of procs) {
      this.lastCpu.set(p.pid, p.cpu);
      this.lastCyc.set(p.pid, p.cyc);
      this.names.set(p.pid, p.name);
    }
    const sample = {
      t: m.t,
      n: procs.length,
      ws: procs.reduce((a, p) => a + p.ws, 0),
      priv: procs.reduce((a, p) => a + p.priv, 0),
      procs,
    };
    this.latest = sample;
    this.samples.push(sample);
    const ready = this.waiters;
    this.waiters = [];
    for (const w of ready) w(sample);
  }

  next() {
    return new Promise((resolve) => this.waiters.push(resolve));
  }

  begin() {
    return { t: this.latest?.t ?? Date.now(), index: this.samples.length, cpu: new Map(this.lastCpu), cyc: new Map(this.lastCyc) };
  }

  async end(mark) {
    await this.next();
    const slice = this.samples.slice(mark.index);
    const last = this.latest;
    const perPid = new Map();
    for (const [pid, cpu] of this.lastCpu) {
      const delta = cpu - (mark.cpu.get(pid) ?? 0);
      const mcyc = ((this.lastCyc.get(pid) ?? 0) - (mark.cyc.get(pid) ?? 0)) / 1e6;
      if (delta > 0 || mcyc > 0 || last.procs.some((p) => p.pid === pid)) perPid.set(pid, { name: this.names.get(pid), cpuMs: delta, mcyc });
    }
    for (const p of last.procs) Object.assign(perPid.get(p.pid) ?? {}, { ws: p.ws, priv: p.priv });
    const cpuMs = [...perPid.values()].reduce((a, p) => a + p.cpuMs, 0);
    const seconds = Math.max((last.t - mark.t) / 1000, 0.001);
    return {
      seconds,
      samples: slice.length,
      cpuMs,
      cpuMsPerMin: (cpuMs / seconds) * 60,
      mcycPerMin: ([...perPid.values()].reduce((a, p) => a + p.mcyc, 0) / seconds) * 60,
      peakProcs: Math.max(...slice.map((s) => s.n), last.n),
      endProcs: last.n,
      peakPrivMB: Math.max(...slice.map((s) => s.priv), last.priv) / MB,
      endPrivMB: last.priv / MB,
      peakWsMB: Math.max(...slice.map((s) => s.ws), last.ws) / MB,
      endWsMB: last.ws / MB,
      perPid: [...perPid.entries()].map(([pid, v]) => ({ pid, ...v })),
    };
  }

  stop() {
    this.child.kill();
  }
}

export function watchApp({ image, port, title, timeoutMs = 60000 }) {
  const child = powershell(["-Mode", "watch", "-Image", image, "-Port", String(port), "-Title", title, "-TimeoutMs", String(timeoutMs)]);
  const events = {};
  let readyResolve;
  const ready = new Promise((r) => (readyResolve = r));
  let doneResolve;
  const done = new Promise((r) => (doneResolve = r));
  createInterface({ input: child.stdout }).on("line", (line) => {
    try {
      const m = JSON.parse(line);
      events[m.event] = m;
      if (m.event === "ready") readyResolve();
      if (m.event === "done") doneResolve();
    } catch {}
  });
  child.on("exit", () => {
    readyResolve();
    doneResolve();
  });
  return { ready, done, events, stop: () => child.kill() };
}
