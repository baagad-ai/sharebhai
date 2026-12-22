import { mkdirSync, writeFileSync } from "node:fs";
import os from "node:os";
import { join, resolve } from "node:path";
import { REPO, Results, killLive, machineInfo, registryLeftovers } from "./common.mjs";
import { writeReport } from "./report.mjs";
import { runAppSuite } from "./suite-app.mjs";
import { runServerSuite } from "./suite-server.mjs";
import { runWebSuite } from "./suite-web.mjs";

const SUITES = { server: runServerSuite, app: runAppSuite, web: runWebSuite };

function parseArgs(argv) {
  const a = { label: null, out: null, only: Object.keys(SUITES), repeat: 3, cache: join(os.tmpdir(), "sharebhai-perf-cache"), portBase: 19800 };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    const v = argv[i + 1];
    if (k === "--label") a.label = v;
    else if (k === "--out") a.out = v;
    else if (k === "--only") a.only = v.split(",");
    else if (k === "--repeat") a.repeat = Number(v);
    else if (k === "--cache") a.cache = v;
    else if (k === "--port-base") a.portBase = Number(v);
    else if (k === "--server-exe") a.serverExe = v;
    else if (k === "--app-exe") a.appExe = v;
    else throw new Error(`unknown argument ${k}`);
    i++;
  }
  if (!a.label || !a.out) throw new Error("usage: node scripts/perf/bench.mjs --label <name> --out <dir> [--only server,app,web] [--repeat N]");
  if (!Number.isInteger(a.repeat) || a.repeat < 1) throw new Error("--repeat must be a whole number of at least 1");
  for (const s of a.only) if (!SUITES[s]) throw new Error(`unknown suite ${s}`);
  return a;
}

function table(results) {
  const rows = Object.entries(results.metrics).map(([name, m]) => {
    let v = m.value;
    if (v === null) v = `null (${results.notMeasured[name] ?? "not measured"})`;
    else if (typeof v === "object") v = JSON.stringify(v);
    return [name, String(v), m.unit && m.unit !== "text" && m.unit !== "path" && m.unit !== "object" ? m.unit : ""];
  });
  const w = Math.max(...rows.map((r) => r[0].length));
  return rows.map(([n, v, u]) => `${n.padEnd(w)}  ${v}${u ? ` ${u}` : ""}`).join("\n");
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const target = process.env.CARGO_TARGET_DIR ?? join(REPO, "target");
  const serverExe = args.serverExe ?? join(target, "release", "phone-share.exe");
  const appExe = args.appExe ?? join(target, "perf-app", "sharebhai-perf.exe");
  let port = args.portBase;
  const ctx = {
    repeat: args.repeat,
    serverExe,
    appExe,
    cacheDir: resolve(args.cache),
    appPortBase: args.portBase + 50,
    nextPort: () => port++,
    log: (m) => console.error(`[${new Date().toISOString().slice(11, 19)}] ${m}`),
  };

  const results = new Results();
  const startedAt = new Date();
  process.once("SIGINT", () => {
    killLive();
    process.exit(130);
  });

  for (const name of args.only) {
    try {
      await SUITES[name](ctx, results);
    } catch (e) {
      results.skip(`${name}.suite`, e.message);
    }
  }
  killLive();

  const leftovers = args.only.includes("app") ? registryLeftovers() : [];
  const doc = {
    label: args.label,
    startedAt: startedAt.toISOString(),
    finishedAt: new Date().toISOString(),
    args: { only: args.only, repeat: args.repeat, portBase: args.portBase },
    machine: machineInfo({ "phone-share.exe": serverExe, "sharebhai.exe (release build)": join(target, "release", "sharebhai.exe"), "sharebhai-perf.exe": appExe }),
    fixtureCache: ctx.cacheDir,
    registryLeftovers: leftovers,
    metrics: results.metrics,
    notMeasured: results.notMeasured,
  };
  mkdirSync(resolve(args.out), { recursive: true });
  const file = join(resolve(args.out), `${args.label}.json`);
  writeFileSync(file, JSON.stringify(doc, null, 2));
  console.log(table(results));
  console.log(`\nwrote ${file}`);
  console.log(`wrote ${writeReport(resolve(args.out))}`);
  if (leftovers.length) {
    console.error(`registry leftovers: ${leftovers.join(", ")}`);
    process.exitCode = 1;
  }
}

main().catch((e) => {
  killLive();
  console.error(e.message);
  process.exit(1);
});
