import { readFileSync, writeFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const FONT = here('../../web/node_modules/@fontsource/outfit/files/outfit-latin-600-normal.woff');
const TEXT = 'sharebhai';
const TRACKING = -0.01;

function tables(buf) {
  if (buf.toString('latin1', 0, 4) !== 'wOFF') throw new Error('not a WOFF 1 font');
  const n = buf.readUInt16BE(12);
  const out = {};
  for (let i = 0; i < n; i++) {
    const e = 44 + i * 20;
    const tag = buf.toString('latin1', e, e + 4);
    const off = buf.readUInt32BE(e + 4);
    const comp = buf.readUInt32BE(e + 8);
    const orig = buf.readUInt32BE(e + 12);
    const raw = buf.subarray(off, off + comp);
    out[tag] = comp < orig ? inflateSync(raw) : raw;
  }
  return out;
}

function cmapLookup(cmap) {
  const n = cmap.readUInt16BE(2);
  for (let i = 0; i < n; i++) {
    const pid = cmap.readUInt16BE(4 + i * 8);
    const eid = cmap.readUInt16BE(6 + i * 8);
    const off = cmap.readUInt32BE(8 + i * 8);
    if (pid === 3 && eid === 1 && cmap.readUInt16BE(off) === 4) {
      const segX2 = cmap.readUInt16BE(off + 6);
      const ends = off + 14;
      const starts = ends + segX2 + 2;
      const deltas = starts + segX2;
      const ranges = deltas + segX2;
      return (code) => {
        for (let s = 0; s < segX2 / 2; s++) {
          const end = cmap.readUInt16BE(ends + s * 2);
          if (code > end) continue;
          const start = cmap.readUInt16BE(starts + s * 2);
          if (code < start) return 0;
          const delta = cmap.readInt16BE(deltas + s * 2);
          const ro = cmap.readUInt16BE(ranges + s * 2);
          if (ro === 0) return (code + delta) & 0xffff;
          const g = cmap.readUInt16BE(ranges + s * 2 + ro + (code - start) * 2);
          return g === 0 ? 0 : (g + delta) & 0xffff;
        }
        return 0;
      };
    }
  }
  throw new Error('no Windows Unicode BMP cmap');
}

function glyphContours(t, gid, longLoca, dx = 0, dy = 0) {
  const loca = t.loca;
  const at = (i) => (longLoca ? loca.readUInt32BE(i * 4) : loca.readUInt16BE(i * 2) * 2);
  const start = at(gid);
  const end = at(gid + 1);
  if (end === start) return [];
  const g = t.glyf.subarray(start, end);
  const nc = g.readInt16BE(0);
  if (nc < 0) {
    let p = 10;
    let contours = [];
    for (;;) {
      const flags = g.readUInt16BE(p);
      const child = g.readUInt16BE(p + 2);
      p += 4;
      let a, b;
      if (flags & 1) { a = g.readInt16BE(p); b = g.readInt16BE(p + 2); p += 4; }
      else { a = g.readInt8(p); b = g.readInt8(p + 1); p += 2; }
      if (!(flags & 2)) throw new Error('point-matched components are not supported');
      if (flags & (0x8 | 0x40 | 0x80)) throw new Error('scaled components are not supported');
      contours = contours.concat(glyphContours(t, child, longLoca, dx + a, dy + b));
      if (!(flags & 0x20)) break;
    }
    return contours;
  }
  const endPts = [];
  for (let i = 0; i < nc; i++) endPts.push(g.readUInt16BE(10 + i * 2));
  const count = endPts[nc - 1] + 1;
  let p = 10 + nc * 2;
  p += 2 + g.readUInt16BE(p);
  const flags = [];
  while (flags.length < count) {
    const f = g[p++];
    flags.push(f);
    if (f & 8) { let r = g[p++]; while (r--) flags.push(f); }
  }
  const read = (short, same) => {
    const vals = [];
    let v = 0;
    for (const f of flags) {
      if (f & short) { const d = g[p++]; v += f & same ? d : -d; }
      else if (!(f & same)) { v += g.readInt16BE(p); p += 2; }
      vals.push(v);
    }
    return vals;
  };
  const xs = read(2, 16);
  const ys = read(4, 32);
  const contours = [];
  let s = 0;
  for (const e of endPts) {
    const pts = [];
    for (let i = s; i <= e; i++) pts.push({ x: xs[i] + dx, y: ys[i] + dy, on: !!(flags[i] & 1) });
    contours.push(pts);
    s = e + 1;
  }
  return contours;
}

function toPath(contours, ox, scale, baseline) {
  const X = (x) => +(ox + x * scale).toFixed(2);
  const Y = (y) => +(baseline - y * scale).toFixed(2);
  let d = '';
  for (const pts of contours) {
    const n = pts.length;
    let first = pts.findIndex((q) => q.on);
    let startPt;
    if (first < 0) {
      startPt = { x: (pts[0].x + pts[1].x) / 2, y: (pts[0].y + pts[1].y) / 2 };
      first = 0;
    } else startPt = pts[first];
    d += `M${X(startPt.x)} ${Y(startPt.y)}`;
    let ctrl = null;
    for (let k = 1; k <= n; k++) {
      const q = pts[(first + k) % n];
      if (q.on) {
        d += ctrl ? `Q${X(ctrl.x)} ${Y(ctrl.y)} ${X(q.x)} ${Y(q.y)}` : `L${X(q.x)} ${Y(q.y)}`;
        ctrl = null;
      } else {
        if (ctrl) {
          const mx = (ctrl.x + q.x) / 2, my = (ctrl.y + q.y) / 2;
          d += `Q${X(ctrl.x)} ${Y(ctrl.y)} ${X(mx)} ${Y(my)}`;
        }
        ctrl = q;
      }
    }
    if (ctrl) d += `Q${X(ctrl.x)} ${Y(ctrl.y)} ${X(startPt.x)} ${Y(startPt.y)}`;
    d += 'Z';
  }
  return d;
}

const t = tables(readFileSync(FONT));
const upm = t.head.readUInt16BE(18);
const longLoca = t.head.readInt16BE(50) === 1;
const numH = t.hhea.readUInt16BE(34);
const advance = (gid) => t.hmtx.readUInt16BE(Math.min(gid, numH - 1) * 4);
const gidOf = cmapLookup(t.cmap);

const SIZE = 100;
const scale = SIZE / upm;
const xHeight = t['OS/2'].readInt16BE(86);
const ascent = Math.round(t.hhea.readInt16BE(4) * scale);
let x = 0;
let d = '';
for (const ch of TEXT) {
  const gid = gidOf(ch.codePointAt(0));
  d += toPath(glyphContours(t, gid, longLoca), x, scale, ascent);
  x += advance(gid) * scale + TRACKING * SIZE;
}
x -= TRACKING * SIZE;

let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
for (const m of d.matchAll(/-?\d+(?:\.\d+)?\s-?\d+(?:\.\d+)?/g)) {
  const [a, b] = m[0].split(/\s/).map(Number);
  minX = Math.min(minX, a); maxX = Math.max(maxX, a);
  minY = Math.min(minY, b); maxY = Math.max(maxY, b);
}
const pad = 0;
const vb = [Math.floor(minX) - pad, Math.floor(minY) - pad, Math.ceil(maxX - minX) + 2 * pad + 1, Math.ceil(maxY - minY) + 2 * pad + 1];
const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb.join(' ')}" data-baseline="${ascent}" data-x-height="${(xHeight * scale).toFixed(2)}" data-font="Outfit SemiBold 600, SIL Open Font License 1.1" data-tracking="${TRACKING}"><path fill="currentColor" d="${d}"/></svg>\n`;
writeFileSync(here('../src/wordmark.svg'), svg);
console.log('wrote brand/src/wordmark.svg', vb.join(' '), 'baseline', ascent, 'x-height', (xHeight * scale).toFixed(2));
