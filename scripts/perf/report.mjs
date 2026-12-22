import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

export const HEADLINE = [
  { key: "app.idle_mcycles_per_min", label: "App idle CPU, exact cycles" },
  { key: "app.idle_cpu_ms_per_min", label: "App idle CPU" },
  { key: "app.settled_private_mb", label: "App private memory, settled" },
  { key: "app.settled_working_set_mb", label: "App working set, settled" },
  { key: "app.rest_working_set_mb", label: "App working set at rest (80 s after start)" },
  { key: "app.startup_first_shape_post_ms", label: "App start to first shape post" },
  { key: "app.settled_process_count", label: "App processes, settled" },
  { key: "server.idle_after_load_mcycles_per_min", label: "Server idle CPU after load, exact cycles" },
  { key: "server.idle_after_load_cpu_ms_per_min", label: "Server idle CPU after load" },
  { key: "server.download_cpu_ms_per_gib", label: "Server CPU per GiB downloaded" },
  { key: "server.upload_cpu_ms_per_gib", label: "Server CPU per GiB uploaded" },
  { key: "server.download_1gib_mb_per_s", label: "Download speed, 1 GiB" },
  { key: "server.upload_1gib_mb_per_s", label: "Upload speed, 1 GiB" },
  { key: "server.burst_64kib_x200_sequential_files_per_s", label: "Small-file burst, one at a time" },
  { key: "web.phone.empty.bytes_after_3s", label: "Phone page bytes after 3 s, empty" },
  { key: "web.island.strip_open_2000_items.nodes", label: "Island DOM nodes, strip open, 2000 items" },
  { key: "web.phone.2000_items.nodes", label: "Phone DOM nodes, 2000 items" },
  { key: "server.history_state_p95_ms", label: "History state p95" },
];

const NOISE = 0.05;
const SUITE_ORDER = ["server", "app", "web"];
const AREA_NAMES = { startup: "Startup", restart: "Startup", idle: "Idle", settled: "Settled memory", text: "Text latency", upload: "Upload", download: "Download", burst: "Small-file bursts", history: "History", registry: "Registry", fixture: "Fixture" };

const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const isNum = (m) => m && typeof m.value === "number" && Number.isFinite(m.value) && m.unit !== "bool";
const higherBetter = (name) => name.includes("per_s");

function trim(n, d) {
  return Number(n.toFixed(d)).toLocaleString("en-US", { maximumFractionDigits: d });
}
function fmt(v) {
  const a = Math.abs(v);
  if (a >= 1000) return trim(v, 0);
  if (a >= 100) return trim(v, 1);
  return trim(v, 2);
}
function fmtAxis(v) {
  const a = Math.abs(v);
  if (a >= 1e6) return `${trim(v / 1e6, 1)}M`;
  if (a >= 1e4) return `${trim(v / 1e3, 1)}K`;
  return trim(v, a >= 100 ? 0 : 2);
}
const signed = (v) => (v > 0 ? "+" : v < 0 ? "−" : "") + fmt(Math.abs(v));

function judge(name, unit, a, b) {
  if (a == null || b == null) return null;
  const delta = b - a;
  const pct = a === 0 ? (b === 0 ? 0 : Infinity * Math.sign(delta)) : delta / Math.abs(a);
  if (Math.abs(pct) < NOISE) return { delta, pct, state: "held", text: "held" };
  const state = (higherBetter(name) ? delta > 0 : delta < 0) ? "better" : "worse";
  const hi = Math.max(Math.abs(a), Math.abs(b));
  const lo = Math.min(Math.abs(a), Math.abs(b));
  let text;
  if (lo === 0) text = state === "better" ? "to zero" : "up from zero";
  else {
    const r = hi / lo;
    const n = r >= 10 ? Math.round(r).toLocaleString("en-US") : r.toFixed(1);
    const faster = higherBetter(name) || unit === "ms";
    const word = faster ? (state === "better" ? "faster" : "slower") : state === "better" ? "less" : "more";
    text = `${n}x ${word}`;
  }
  return { delta, pct, state, text };
}

function loadRounds(dir) {
  const manifestPath = join(dir, "rounds.json");
  const manifest = existsSync(manifestPath) ? JSON.parse(readFileSync(manifestPath, "utf8")) : [];
  const runs = new Map();
  for (const f of readdirSync(dir)) {
    if (!f.endsWith(".json") || f === "rounds.json") continue;
    const doc = JSON.parse(readFileSync(join(dir, f), "utf8"));
    if (doc && doc.label && doc.metrics && typeof doc.metrics === "object") runs.set(doc.label, doc);
  }
  const rounds = [];
  const used = new Set();
  const make = (entry, doc) => ({
    label: doc.label,
    title: entry.title || doc.label,
    date: entry.date || String(doc.startedAt || "").slice(0, 10),
    commit: entry.commit || String(doc.machine?.gitSha || "").slice(0, 7),
    summary: entry.summary || "",
    changes: Array.isArray(entry.changes) ? entry.changes : [],
    doc,
  });
  for (const e of manifest) {
    const doc = runs.get(e.label);
    if (doc && !used.has(e.label)) {
      rounds.push(make(e, doc));
      used.add(e.label);
    }
  }
  const rest = [...runs.values()].filter((d) => !used.has(d.label)).sort((a, b) => String(a.startedAt).localeCompare(String(b.startedAt)));
  for (const d of rest) rounds.push(make({}, d));
  return rounds;
}

function areaOf(name) {
  const parts = name.split(".");
  const suite = parts[0];
  const rest = parts.slice(1);
  if (rest.length > 1) return { suite, area: rest.slice(0, -1).join(" · "), short: rest[rest.length - 1] };
  const tok = rest[0].split("_")[0];
  return { suite, area: AREA_NAMES[tok] || tok, short: rest[0] };
}

function niceMax(max) {
  if (max <= 0) return 1;
  const m = max * 1.1;
  const mag = 10 ** Math.floor(Math.log10(m));
  const f = m / mag;
  return (f <= 1 ? 1 : f <= 2 ? 2 : f <= 5 ? 5 : 10) * mag;
}

function icon(state) {
  return `<svg class="ic" width="12" height="12" aria-hidden="true"><use href="#i-${state}"/></svg>`;
}
const STATE_WORD = { better: "better", worse: "worse", held: "held" };

function sparkline(vals) {
  const pts = vals.map((v, i) => ({ v, i })).filter((p) => p.v != null);
  const W = 96, H = 28, pad = 4;
  if (!pts.length) return "";
  const n = vals.length;
  const min = Math.min(...pts.map((p) => p.v));
  const max = Math.max(...pts.map((p) => p.v));
  const x = (i) => (n === 1 ? W / 2 : pad + (i * (W - 2 * pad)) / (n - 1));
  const y = (v) => (max === min ? H / 2 : H - pad - ((v - min) / (max - min)) * (H - 2 * pad));
  const line = pts.map((p) => `${x(p.i).toFixed(1)},${y(p.v).toFixed(1)}`).join(" ");
  const last = pts[pts.length - 1];
  return `<svg class="spark" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" aria-hidden="true">${pts.length > 1 ? `<polyline points="${line}" fill="none" stroke="var(--muted)" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/>` : ""}<circle cx="${x(last.i).toFixed(1)}" cy="${y(last.v).toFixed(1)}" r="4" fill="var(--series)" stroke="var(--surface)" stroke-width="2"/></svg>`;
}

function trendChart(h, rounds, series, unit) {
  const W = 320, H = 176, L = 46, R = 18, T = 26, B = 28;
  const n = rounds.length;
  const vals = series.filter((v) => v != null);
  const upper = niceMax(Math.max(...vals));
  const px = (i) => (n === 1 ? (L + W - R) / 2 : L + (i * (W - L - R)) / (n - 1));
  const py = (v) => T + (1 - v / upper) * (H - T - B);
  const slot = n === 1 ? W - L - R : (W - L - R) / (n - 1);
  const ticks = [0, upper / 2, upper];
  let g = "";
  for (const t of ticks) {
    g += `<line x1="${L}" x2="${W - R}" y1="${py(t).toFixed(1)}" y2="${py(t).toFixed(1)}" stroke="${t === 0 ? "var(--axis)" : "var(--grid)"}" stroke-width="1"/>`;
    g += `<text x="${L - 6}" y="${(py(t) + 4).toFixed(1)}" text-anchor="end" class="tick">${fmtAxis(t)}</text>`;
  }
  g += `<text x="2" y="12" text-anchor="start" class="tick unit">${esc(unit)}</text>`;
  const step = Math.max(1, Math.ceil(n / Math.max(1, Math.floor((W - L - R) / 52))));
  rounds.forEach((r, i) => {
    if (i % step === 0 || i === n - 1) {
      const lab = r.label.length > 12 ? `${r.label.slice(0, 11)}…` : r.label;
      g += `<text x="${px(i).toFixed(1)}" y="${H - 8}" text-anchor="${n === 1 ? "middle" : i === 0 ? "start" : i === n - 1 ? "end" : "middle"}" class="tick">${esc(lab)}</text>`;
    }
  });
  const pts = series.map((v, i) => (v == null ? null : `${px(i).toFixed(1)},${py(v).toFixed(1)}`)).filter(Boolean);
  if (pts.length > 1) g += `<polyline points="${pts.join(" ")}" fill="none" stroke="var(--series)" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/>`;
  rounds.forEach((r, i) => {
    const v = series[i];
    if (v == null) return;
    const prev = i > 0 ? judge(h.key, unit, series[i - 1], v) : null;
    const base = i > 0 ? judge(h.key, unit, series[0], v) : null;
    const desc = (j) => (j ? `${signed(j.delta)} ${unit} (${j.state}, ${j.text})` : "");
    const x0 = n === 1 ? L : px(i) - slot / 2;
    const x1 = n === 1 ? W - R : px(i) + slot / 2;
    const lx = Math.max(L, x0);
    const w = Math.min(W - R, x1) - lx;
    g += `<g class="pt"><line class="xh" x1="${px(i).toFixed(1)}" x2="${px(i).toFixed(1)}" y1="${T}" y2="${H - B}" stroke="var(--axis)" stroke-width="1"/><circle cx="${px(i).toFixed(1)}" cy="${py(v).toFixed(1)}" r="4" fill="var(--series)" stroke="var(--surface)" stroke-width="2"/><rect class="hit" x="${lx.toFixed(1)}" y="${T - 6}" width="${Math.max(24, w).toFixed(1)}" height="${H - T - B + 12}" fill="transparent" tabindex="0" data-round="${esc(r.title)}" data-val="${esc(`${fmt(v)} ${unit}`)}" data-prev="${esc(desc(prev))}" data-base="${esc(desc(base))}" aria-label="${esc(`${r.title}: ${fmt(v)} ${unit}`)}"/></g>`;
  });
  const lastI = series.map((v) => v != null).lastIndexOf(true);
  g += `<text x="${Math.min(W - 2, px(lastI) + 2).toFixed(1)}" y="${(py(series[lastI]) - 9).toFixed(1)}" text-anchor="${lastI === n - 1 && n > 1 ? "end" : "middle"}" class="endlab">${fmt(series[lastI])}</text>`;
  return `<svg class="chart" viewBox="0 0 ${W} ${H}" role="img" aria-label="${esc(h.label)} by round, ${unit}">${g}</svg>`;
}

function chips(counts) {
  return ["better", "worse", "held"]
    .map((s) => `<span class="chip ${s}">${icon(s)}${counts[s]} ${s === "better" ? "improved" : s === "worse" ? "regressed" : "held"}</span>`)
    .join("");
}

function build(dir) {
  const rounds = loadRounds(dir);
  if (!rounds.length) throw new Error(`no run files with metrics in ${dir}`);
  const n = rounds.length;
  const names = [];
  const seen = new Set();
  for (const r of rounds) for (const k of Object.keys(r.doc.metrics)) if (!seen.has(k)) (seen.add(k), names.push(k));
  const metricAt = (r, k) => r.doc.metrics[k];
  const numericNames = names.filter((k) => rounds.some((r) => isNum(metricAt(r, k))));
  const unitOf = (k) => rounds.map((r) => metricAt(r, k)?.unit).find(Boolean) || "";
  const valuesOf = (k) => rounds.map((r) => (isNum(metricAt(r, k)) ? metricAt(r, k).value : null));

  const counts = (i, j) => {
    const c = { better: 0, worse: 0, held: 0 };
    for (const k of numericNames) {
      const v = valuesOf(k);
      const res = judge(k, unitOf(k), v[i], v[j]);
      if (res) c[res.state]++;
    }
    return c;
  };

  const latest = rounds[n - 1];
  const m = latest.doc.machine || {};
  const osm = /^(.*?)\s+(\d+\.\d+\.\d+)$/.exec(m.os || "");
  const machineLine = [m.cpuModel && m.cpuModel.replace(/\((R|TM)\)/g, "").replace(/\s+/g, " ").trim(), m.logicalCores && `${m.logicalCores} logical cores`, m.ramGB && `${m.ramGB} GB RAM`, osm ? `${osm[1].replace(/^Microsoft /, "")}, build ${osm[2]}` : m.os].filter(Boolean).join(" · ");
  const updated = new Date().toISOString().slice(0, 16).replace("T", " ") + " UTC";

  const tiles = HEADLINE.filter((h) => numericNames.includes(h.key))
    .map((h) => {
      const v = valuesOf(h.key);
      const unit = unitOf(h.key);
      const first = v[0];
      const last = v[n - 1];
      const j = n > 1 ? judge(h.key, unit, first, last) : null;
      const dirHint = higherBetter(h.key) ? "higher is better" : "lower is better";
      const move = n > 1 && first != null ? `<div class="move"><span>${fmt(first)}</span><span class="arrow" aria-hidden="true">→</span><strong>${last == null ? "—" : fmt(last)}</strong> <span class="u">${esc(unit)}</span></div>` : `<div class="move"><strong>${last == null ? "—" : fmt(last)}</strong> <span class="u">${esc(unit)}</span></div>`;
      const verdict = j ? `<div class="verdict ${j.state}">${icon(j.state)}<span>${esc(j.text)}</span><span class="sr"> (${STATE_WORD[j.state]})</span></div>` : `<div class="verdict held">${n > 1 ? "no data" : "baseline only"}</div>`;
      return `<li class="tile"><div class="tl">${esc(h.label)}</div>${move}${verdict}<div class="tfoot">${sparkline(v)}<span class="hint">${dirHint}</span></div></li>`;
    })
    .join("");

  const timeline = rounds
    .map((r, i) => {
      const prev = i > 0 ? `<div class="cmp"><span class="cl">vs previous</span>${chips(counts(i - 1, i))}</div>` : "";
      const base = i > 1 ? `<div class="cmp"><span class="cl">vs baseline</span>${chips(counts(0, i))}</div>` : "";
      const ref = i === 0 ? `<div class="cmp"><span class="cl">Reference round for every comparison</span></div>` : "";
      return `<li class="round"><div class="rh"><h3>${esc(r.title)}</h3><span class="meta">${esc(r.date)}${r.commit ? ` · <code>${esc(r.commit)}</code>` : ""} · <span class="lbl">${esc(r.label)}</span></span></div>${r.summary ? `<p>${esc(r.summary)}</p>` : ""}${r.changes.length ? `<ul class="changes">${r.changes.map((c) => `<li>${esc(c)}</li>`).join("")}</ul>` : ""}${ref}${prev}${base}</li>`;
    })
    .join("");

  const charts = HEADLINE.filter((h) => numericNames.includes(h.key))
    .map((h) => {
      const v = valuesOf(h.key);
      const unit = unitOf(h.key);
      const rows = rounds.map((r, i) => `<tr><th scope="row">${esc(r.title)}</th><td>${v[i] == null ? "—" : fmt(v[i])}</td></tr>`).join("");
      return `<figure class="card"><figcaption><strong>${esc(h.label)}</strong><span class="sub">${esc(h.key)} · ${esc(unit)} · ${higherBetter(h.key) ? "higher is better" : "lower is better"}</span></figcaption>${trendChart(h, rounds, v, unit)}<details class="vals"><summary>Values as a table</summary><table class="mini"><thead><tr><th>Round</th><th>${esc(unit)}</th></tr></thead><tbody>${rows}</tbody></table></details></figure>`;
    })
    .join("");

  const splitKey = "app.idle_split_by_process";
  const splitRounds = rounds.map((r, i) => ({ r, i, val: metricAt(r, splitKey)?.value })).filter((x) => x.val && typeof x.val === "object");
  const splitBlocks = splitRounds
    .map((x, idx) => {
      const rows = Object.entries(x.val);
      const maxCpu = Math.max(1, ...rows.map(([, o]) => o.cpuMsPerMin || 0));
      const maxMem = Math.max(1, ...rows.map(([, o]) => o.privateMB || 0));
      const sum = (f) => rows.reduce((a, [, o]) => a + (o[f] || 0), 0);
      const bar = (v, max) => `<span class="bar"><i style="width:${Math.max(v > 0 ? 2 : 0, (v / max) * 100).toFixed(1)}%"></i></span>`;
      const body = rows
        .sort((a, b) => (b[1].cpuMsPerMin || 0) - (a[1].cpuMsPerMin || 0))
        .map(([k, o]) => `<tr><th scope="row">${esc(k)}</th><td>${o.processes}</td><td><div class="bc">${bar(o.privateMB, maxMem)}<span>${fmt(o.privateMB)}</span></div></td><td>${fmt(o.workingSetMB)}</td><td><div class="bc">${bar(o.cpuMsPerMin, maxCpu)}<span>${fmt(o.cpuMsPerMin)}</span></div></td></tr>`)
        .join("");
      return `<details class="split"${idx === splitRounds.length - 1 ? " open" : ""}><summary>${esc(x.r.title)}</summary><div class="scroll"><table><thead><tr><th>Process role</th><th>Procs</th><th>Private MB</th><th>Working set MB</th><th>CPU ms/min</th></tr></thead><tbody>${body}<tr class="tot"><th scope="row">Total</th><td>${fmt(sum("processes"))}</td><td>${fmt(sum("privateMB"))}</td><td>${fmt(sum("workingSetMB"))}</td><td>${fmt(sum("cpuMsPerMin"))}</td></tr></tbody></table></div></details>`;
    })
    .reverse()
    .join("");

  const suites = [...new Set([...SUITE_ORDER, ...numericNames.map((k) => k.split(".")[0])])].filter((s) => numericNames.some((k) => k.startsWith(`${s}.`)));
  const showChange = n > 1;
  const head = `<tr><th class="stick">Metric</th><th>Unit</th>${rounds.map((r) => `<th class="num" title="${esc(r.title)}">${esc(r.label)}</th>`).join("")}${showChange ? `<th class="num">Change vs baseline</th><th>Verdict</th>` : ""}</tr>`;
  const cols = 2 + n + (showChange ? 2 : 0);
  const tables = suites
    .map((s) => {
      const ks = numericNames.filter((k) => k.startsWith(`${s}.`));
      const areas = new Map();
      for (const k of ks) {
        const a = areaOf(k);
        if (!areas.has(a.area)) areas.set(a.area, []);
        areas.get(a.area).push({ k, short: a.short });
      }
      let body = "";
      for (const [area, items] of areas) {
        body += `<tr class="area"><th class="stick" colspan="${cols}">${esc(area)}</th></tr>`;
        for (const { k, short } of items) {
          const v = valuesOf(k);
          const unit = unitOf(k);
          const j = showChange ? judge(k, unit, v[0], v[n - 1]) : null;
          let tail = "";
          if (showChange) {
            tail = j ? `<td class="num ${j.state}">${signed(j.delta)}${Number.isFinite(j.pct) ? ` <span class="pct">(${j.pct > 0 ? "+" : j.pct < 0 ? "−" : ""}${(Math.abs(j.pct) * 100).toFixed(Math.abs(j.pct) >= 1 ? 0 : 1)}%)</span>` : ""}</td><td class="verdict ${j.state}">${icon(j.state)}<span>${esc(j.text)}</span><span class="sr"> (${STATE_WORD[j.state]})</span></td>` : `<td class="num">—</td><td>—</td>`;
          }
          body += `<tr data-n="${esc(k.toLowerCase())}"><th class="stick" scope="row" title="${esc(k)}">${esc(short)}</th><td class="u">${esc(unit)}</td>${v.map((x) => `<td class="num">${x == null ? "—" : fmt(x)}</td>`).join("")}${tail}</tr>`;
        }
      }
      return `<details class="suite" open><summary><h3>${esc(s)} <span class="count">${ks.length} metrics</span></h3></summary><div class="scroll"><table class="all"><thead>${head}</thead><tbody>${body}</tbody></table></div></details>`;
    })
    .join("");

  const plain = names.filter((k) => !numericNames.includes(k) && k !== splitKey);
  const nonNum = plain.length
    ? `<div class="scroll"><table><thead><tr><th>Metric</th>${rounds.map((r) => `<th>${esc(r.label)}</th>`).join("")}</tr></thead><tbody>${plain
        .map((k) => `<tr><th scope="row">${esc(k)}</th>${rounds.map((r) => {
          const mt = metricAt(r, k);
          if (!mt) return "<td>—</td>";
          const val = typeof mt.value === "object" ? JSON.stringify(mt.value) : String(mt.value);
          return `<td class="txt">${esc(val)}</td>`;
        }).join("")}</tr>`)
        .join("")}</tbody></table></div>`
    : `<p class="muted">None.</p>`;

  const nm = rounds
    .map((r) => {
      const raw = r.doc.notMeasured;
      const entries = Array.isArray(raw) ? raw.map((x) => (typeof x === "string" ? [x, ""] : [x.name || JSON.stringify(x), x.reason || ""])) : Object.entries(raw || {});
      return `<div class="card"><h3>${esc(r.title)}</h3>${entries.length ? `<ul class="nm">${entries.map(([k, why]) => `<li><code>${esc(k)}</code>${why ? ` <span class="muted">${esc(String(why))}</span>` : ""}</li>`).join("")}</ul>` : `<p class="muted">Nothing recorded as not measured.</p>`}</div>`;
    })
    .join("");

  const css = `
:root{color-scheme:light dark;--plane:#f9f9f9;--surface:#fff;--ink:#191919;--ink2:#666;--grid:#e7e7e7;--axis:#c2c2c2;--line:rgba(11,11,11,.10);--series:#257de0;--muted:#8a8a8a;--good:#006c10;--bad:#b3261e;--wash:rgba(11,11,11,.04);--bar:#257de0}
@media (prefers-color-scheme:dark){:root{--plane:#0b0b0b;--surface:#191919;--ink:#efefef;--ink2:#9c9c9c;--grid:#303030;--axis:#474747;--line:rgba(255,255,255,.10);--series:#338ced;--muted:#6b6b6b;--good:#53c556;--bad:#eb6263;--wash:rgba(255,255,255,.05);--bar:#338ced}}
*{box-sizing:border-box}
html{-webkit-text-size-adjust:100%}
body{margin:0;background:var(--plane);color:var(--ink);font:14px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif;overflow-wrap:break-word}
.wrap{max-width:1240px;margin:0 auto;padding:20px 16px 56px}
h1{font-size:24px;line-height:1.2;margin:0 0 6px;font-weight:600}
h2{font-size:17px;margin:40px 0 4px;font-weight:600}
h3{font-size:14px;margin:0;font-weight:600}
p{margin:6px 0}
code{font:12px ui-monospace,"Cascadia Mono",Consolas,monospace}
.sub,.muted,.hint,.meta,.cl,.pct,.u{color:var(--ink2)}
.lede{color:var(--ink2);margin:0 0 12px;max-width:72ch}
.head .machine{color:var(--ink2);margin:0}
.facts{display:flex;flex-wrap:wrap;gap:4px 20px;margin:8px 0 0;color:var(--ink2)}
.facts strong{color:var(--ink);font-weight:600}
nav{display:flex;flex-wrap:wrap;gap:4px 16px;margin:16px 0 0;padding-top:12px;border-top:1px solid var(--line)}
nav a{color:var(--ink);text-decoration:underline;text-decoration-color:var(--axis);text-underline-offset:3px;padding:4px 0}
a:focus-visible,summary:focus-visible,input:focus-visible,.hit:focus-visible{outline:2px solid var(--series);outline-offset:2px}
.card{background:var(--surface);border:1px solid var(--line);border-radius:8px;padding:12px 14px;min-width:0}
.tiles{list-style:none;margin:12px 0 0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:12px}
.tile{background:var(--surface);border:1px solid var(--line);border-radius:8px;padding:12px 14px;min-width:0;display:flex;flex-direction:column;gap:6px}
.tl{color:var(--ink2);font-size:13px}
.move{font-size:13px;color:var(--ink2);display:flex;flex-wrap:wrap;gap:0 6px;align-items:baseline}
.move strong{font-size:26px;line-height:1.15;color:var(--ink);font-weight:600}
.move .arrow{color:var(--axis)}
.verdict{display:flex;align-items:center;gap:6px;font-weight:600;font-size:13px}
.verdict.better,.num.better,.chip.better{color:var(--good)}
.verdict.worse,.num.worse,.chip.worse{color:var(--bad)}
.verdict.held,.chip.held{color:var(--ink2)}
.ic{flex:none;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.sr{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap}
.tfoot{display:flex;justify-content:space-between;align-items:center;gap:8px;margin-top:auto;padding-top:4px}
.hint{font-size:12px}
.spark{display:block;flex:none}
.rounds{list-style:none;margin:12px 0 0;padding:0;display:grid;gap:12px}
.round{background:var(--surface);border:1px solid var(--line);border-radius:8px;padding:12px 14px}
.rh{display:flex;flex-wrap:wrap;align-items:baseline;gap:2px 12px}
.changes{margin:6px 0;padding-left:20px}
.cmp{display:flex;flex-wrap:wrap;align-items:center;gap:6px 8px;margin-top:8px}
.cl{min-width:92px;font-size:13px}
.chip{display:inline-flex;align-items:center;gap:5px;border:1px solid var(--line);border-radius:999px;padding:1px 10px 1px 8px;font-size:13px;font-weight:600}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:12px;margin-top:12px}
figure.card{margin:0}
figcaption{display:flex;flex-direction:column;gap:0;margin-bottom:4px}
figcaption .sub{font-size:12px;overflow-wrap:anywhere}
.chart{display:block;width:100%;height:auto}
.tick{font-size:11px;fill:var(--ink2);font-variant-numeric:tabular-nums}
.endlab{font-size:11px;fill:var(--ink);font-weight:600;font-variant-numeric:tabular-nums}
.xh{opacity:0}
.pt:hover .xh,.pt:focus-within .xh{opacity:1}
.hit{cursor:crosshair}
.vals{margin-top:4px}
summary{cursor:pointer;color:var(--ink2);padding:4px 0}
.scroll{position:relative;overflow-x:auto;border:1px solid var(--line);border-radius:8px;background:var(--surface);margin-top:8px;max-width:100%}
table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}
th,td{padding:5px 10px;text-align:left;border-bottom:1px solid var(--grid);white-space:nowrap}
thead th{font-weight:600;color:var(--ink2);font-size:12px;position:sticky;top:0;background:var(--surface)}
tbody th{font-weight:400}
.num{text-align:right}
td.u{color:var(--ink2);font-size:12px}
td.txt{white-space:normal;min-width:160px;overflow-wrap:anywhere}
tr.area th{background:var(--wash);font-weight:600;font-size:12px;color:var(--ink2);text-transform:none}
tr.tot th,tr.tot td{font-weight:600}
.stick{position:sticky;left:0;background:var(--surface);z-index:1}
tr.area th.stick{background:var(--wash)}
.stick{box-shadow:1px 0 0 var(--grid)}
td.verdict{font-weight:600}
td.verdict svg{vertical-align:-1px;margin-right:6px}
.mini{width:auto;min-width:200px}
.mini th,.mini td{padding:3px 10px}
.mini td{text-align:right}
.suite{margin-top:12px}
.suite summary h3{display:inline;font-size:15px;color:var(--ink)}
.count{color:var(--ink2);font-weight:400;font-size:13px}
.filter{display:flex;flex-wrap:wrap;gap:8px 16px;align-items:center;margin:12px 0 0}
.filter input{font:inherit;color:var(--ink);background:var(--surface);border:1px solid var(--axis);border-radius:6px;padding:6px 10px;min-width:0;width:min(100%,320px)}
.bc{display:flex;align-items:center;gap:8px;min-width:150px}
.bc span:last-child{min-width:48px;text-align:right}
.bar{flex:1;height:8px;border-radius:4px;background:var(--grid);min-width:60px;overflow:hidden}
.bar i{display:block;height:100%;background:var(--bar);border-radius:4px}
.split{margin-top:8px}
.nmgrid{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:12px;margin-top:12px}
.nm{margin:6px 0 0;padding-left:20px}
.how{margin:12px 0 0;padding-left:20px;max-width:80ch}
.how li{margin:4px 0}
#tip{position:fixed;z-index:10;pointer-events:none;background:var(--surface);color:var(--ink);border:1px solid var(--axis);border-radius:6px;padding:8px 10px;font-size:12px;max-width:260px;box-shadow:0 4px 14px rgba(0,0,0,.16);display:none}
#tip strong{display:block;font-size:15px;font-variant-numeric:tabular-nums}
#tip .r{color:var(--ink2)}
#tip .k{display:inline-block;width:10px;height:0;border-top:2px solid var(--series);vertical-align:middle;margin-right:6px}
@media (max-width:520px){.wrap{padding:14px 12px 48px}h1{font-size:21px}.tiles,.grid,.nmgrid{grid-template-columns:1fr}.cl{min-width:0;width:100%}}
@media (prefers-reduced-motion:no-preference){.xh{transition:opacity .08s}}
`;

  const js = `
(function(){
var tip=document.getElementById('tip');
function line(cls,txt){var d=document.createElement('div');d.className=cls;d.textContent=txt;return d}
function show(el,x,y){
 tip.textContent='';
 tip.appendChild(line('r',el.dataset.round));
 var s=document.createElement('strong');var k=document.createElement('span');k.className='k';s.appendChild(k);s.appendChild(document.createTextNode(el.dataset.val));tip.appendChild(s);
 if(el.dataset.prev)tip.appendChild(line('r','vs previous: '+el.dataset.prev));
 if(el.dataset.base)tip.appendChild(line('r','vs baseline: '+el.dataset.base));
 tip.style.display='block';
 var w=tip.offsetWidth,h=tip.offsetHeight;
 var l=Math.max(8,Math.min(x+12,innerWidth-w-8));
 var t=y-h-12;if(t<8)t=y+16;
 tip.style.left=l+'px';tip.style.top=t+'px';
}
function hide(){tip.style.display='none'}
document.addEventListener('pointermove',function(e){var h=e.target.closest&&e.target.closest('.hit');if(h)show(h,e.clientX,e.clientY);else hide()});
document.addEventListener('pointerdown',function(e){var h=e.target.closest&&e.target.closest('.hit');if(h)show(h,e.clientX,e.clientY);else hide()});
document.addEventListener('focusin',function(e){var h=e.target.closest&&e.target.closest('.hit');if(h){var r=h.getBoundingClientRect();show(h,r.left+r.width/2,r.top+r.height/2)}});
document.addEventListener('focusout',hide);
document.addEventListener('scroll',hide,true);
var f=document.getElementById('filter');
f.addEventListener('input',function(){
 var q=f.value.trim().toLowerCase();
 document.querySelectorAll('table.all tbody tr[data-n]').forEach(function(r){r.hidden=q!==''&&r.dataset.n.indexOf(q)<0});
 document.querySelectorAll('table.all tbody tr.area').forEach(function(a){
  var n=a.nextElementSibling,any=false;
  while(n&&!n.classList.contains('area')){if(!n.hidden)any=true;n=n.nextElementSibling}
  a.hidden=!any;
 });
});
})();
`;

  const title = "sharebhai performance";
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="color-scheme" content="light dark">
<title>${title}</title>
<style>${css}</style>
</head>
<body>
<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>
<symbol id="i-better" viewBox="0 0 12 12"><path d="M2 6.5 4.8 9 10 3"/></symbol>
<symbol id="i-worse" viewBox="0 0 12 12"><path d="M3 3l6 6M9 3l-6 6"/></symbol>
<symbol id="i-held" viewBox="0 0 12 12"><path d="M2.5 6h7"/></symbol>
</defs></svg>
<div class="wrap">
<header class="head">
<h1>${title}</h1>
<p class="machine">${esc(machineLine)}</p>
<div class="facts"><span>Last updated <strong>${updated}</strong></span><span>Rounds <strong>${n}</strong></span><span>Latest <strong>${esc(latest.title)}</strong></span><span>Metrics <strong>${numericNames.length}</strong> numeric</span></div>
<nav aria-label="Sections"><a href="#headline">Headline</a><a href="#rounds">Rounds</a><a href="#trends">Trends</a><a href="#all">All metrics</a><a href="#notmeasured">Not measured</a><a href="#how">How to read</a></nav>
</header>
<main>
<section id="headline" aria-labelledby="h-headline"><h2 id="h-headline">Headline metrics</h2><p class="lede">${n > 1 ? `First round to latest round (${esc(latest.title)}). The factor says how much better or worse; the small line shows every round.` : "One round so far, so these are the starting values. Factors appear once a second round exists."}</p><ul class="tiles">${tiles}</ul></section>
<section id="rounds" aria-labelledby="h-rounds"><h2 id="h-rounds">Rounds</h2><p class="lede">Counts compare every numeric metric a round shares with the one before it and with the baseline. Changes under 5% count as held.</p><ol class="rounds">${timeline}</ol></section>
<section id="trends" aria-labelledby="h-trends"><h2 id="h-trends">Trends</h2><p class="lede">One chart per headline metric. Hover, tap or focus a point for its value and change.</p><div class="grid">${charts}</div></section>
<section id="all" aria-labelledby="h-all"><h2 id="h-all">All metrics</h2><p class="lede">Every numeric metric, one column per round.${showChange ? " The last two columns compare the latest round with the baseline." : ""} Changes under 5% are held, shown in grey. Green is better, red is worse, each with a mark and a word.</p>
${splitBlocks ? `<h3 style="margin-top:16px">App processes at idle</h3><p class="muted">${esc(splitKey)}: private memory and CPU by process role, busiest first.</p>${splitBlocks}` : ""}
<div class="filter"><label for="filter" class="muted">Filter metrics</label><input id="filter" type="search" placeholder="for example upload or nodes" autocomplete="off"></div>
${tables}
<h3 style="margin-top:20px">Not numeric</h3><p class="muted">Flags, labels and other values. Not compared.</p>${nonNum}
</section>
<section id="notmeasured" aria-labelledby="h-nm"><h2 id="h-nm">Not measured</h2><p class="lede">Things a round could not measure, with the reason it recorded.</p><div class="nmgrid">${nm}</div></section>
<section id="how" aria-labelledby="h-how"><h2 id="h-how">How to read this</h2><ul class="how"><li>Each value is the median of repeated runs (three by default), not a single sample.</li><li>Idle CPU is read from process times with a resolution of about 15 ms, so very small idle numbers move in steps.</li><li>All network traffic is loopback on one machine. Real Wi-Fi speed and phone hardware are not in these numbers.</li><li>Noise band: a change under 5% is shown as held, neither better nor worse. Run-to-run spread on this PC is often that large.</li><li>Higher is better for throughput (names with per_s). Lower is better for everything else: time, memory, bytes, counts, nodes, CPU.</li><li>The factor is the larger value divided by the smaller, so 9.8x less means the metric fell to about a tenth.</li></ul></section>
</main>
</div>
<div id="tip" role="status"></div>
<script>${js}</script>
</body>
</html>
`;
}

export function writeReport(dir, out) {
  const d = resolve(dir);
  const file = out ? resolve(out) : join(d, "index.html");
  writeFileSync(file, build(d));
  return file;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const argv = process.argv.slice(2);
  const get = (k) => (argv.includes(k) ? argv[argv.indexOf(k) + 1] : null);
  const dir = get("--dir");
  if (!dir) {
    console.error("usage: node scripts/perf/report.mjs --dir <perf folder> [--out <file>]");
    process.exit(1);
  }
  console.log(`wrote ${writeReport(dir, get("--out"))}`);
}
