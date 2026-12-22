import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '../web/node_modules/playwright/index.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const src = (p) => join(root, 'brand', 'src', p);
const read = (p) => readFileSync(src(p), 'utf8');
const out = (p, data) => {
  const full = join(root, p);
  mkdirSync(dirname(full), { recursive: true });
  writeFileSync(full, data);
  return p;
};

const HAND_TUNED = [16, 20, 24, 30, 32, 36, 40];
const markFor = (size) => (HAND_TUNED.includes(size) ? read(`mark-${size}.svg`) : read('mark.svg'));


const wordmark = read('wordmark.svg');
const fontUrl = (w) =>
  'data:font/woff2;base64,' + readFileSync(join(root, 'web', 'node_modules', '@fontsource', 'outfit', 'files', `outfit-latin-${w}-normal.woff2`)).toString('base64');
const fill = (html) =>
  html
    .replaceAll('{{GLASS}}', read('templates/_glass.css'))
    .replaceAll('{{MARK}}', read('mark.svg'))
    .replaceAll('{{MARK_SQUARE}}', read('mark-square.svg'))
    .replaceAll('{{MARK_32}}', read('mark-32.svg'))
    .replaceAll('{{GLYPH}}', read('glyph.svg'))
    .replaceAll('{{WORDMARK}}', wordmark)
    .replaceAll('{{OUTFIT_400}}', fontUrl(400))
    .replaceAll('{{OUTFIT_500}}', fontUrl(500))
    .replaceAll('{{OUTFIT_600}}', fontUrl(600));

function icoFile(frames) {
  const dir = Buffer.alloc(6 + frames.length * 16);
  dir.writeUInt16LE(0, 0);
  dir.writeUInt16LE(1, 2);
  dir.writeUInt16LE(frames.length, 4);
  const blobs = [];
  let offset = dir.length;
  frames.forEach((f, i) => {
    const blob = f.size >= 64 ? f.png : dib(f.size, f.rgba);
    const e = 6 + i * 16;
    dir[e] = f.size >= 256 ? 0 : f.size;
    dir[e + 1] = f.size >= 256 ? 0 : f.size;
    dir.writeUInt16LE(1, e + 4);
    dir.writeUInt16LE(32, e + 6);
    dir.writeUInt32LE(blob.length, e + 8);
    dir.writeUInt32LE(offset, e + 12);
    offset += blob.length;
    blobs.push(blob);
  });
  return Buffer.concat([dir, ...blobs]);
}

function dib(size, rgba) {
  const header = Buffer.alloc(40);
  header.writeUInt32LE(40, 0);
  header.writeInt32LE(size, 4);
  header.writeInt32LE(size * 2, 8);
  header.writeUInt16LE(1, 12);
  header.writeUInt16LE(32, 14);
  header.writeUInt32LE(size * size * 4, 20);
  const px = Buffer.alloc(size * size * 4);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const s = (y * size + x) * 4;
      const d = ((size - 1 - y) * size + x) * 4;
      px[d] = rgba[s + 2];
      px[d + 1] = rgba[s + 1];
      px[d + 2] = rgba[s];
      px[d + 3] = rgba[s + 3];
    }
  }
  const maskRow = Math.ceil(size / 32) * 4;
  return Buffer.concat([header, px, Buffer.alloc(maskRow * size)]);
}

function icnsFile(entries) {
  const parts = entries.map(([type, png]) => {
    const h = Buffer.alloc(8);
    h.write(type, 0, 'latin1');
    h.writeUInt32BE(png.length + 8, 4);
    return Buffer.concat([h, png]);
  });
  const body = Buffer.concat(parts);
  const h = Buffer.alloc(8);
  h.write('icns', 0, 'latin1');
  h.writeUInt32BE(body.length + 8, 4);
  return Buffer.concat([h, body]);
}

function bmp24(w, h, rgba) {
  const row = Math.ceil((w * 3) / 4) * 4;
  const file = Buffer.alloc(54 + row * h);
  file.write('BM', 0, 'latin1');
  file.writeUInt32LE(file.length, 2);
  file.writeUInt32LE(54, 10);
  file.writeUInt32LE(40, 14);
  file.writeInt32LE(w, 18);
  file.writeInt32LE(h, 22);
  file.writeUInt16LE(1, 26);
  file.writeUInt16LE(24, 28);
  file.writeUInt32LE(row * h, 34);
  file.writeInt32LE(3780, 38);
  file.writeInt32LE(3780, 42);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const s = (y * w + x) * 4;
      const d = 54 + (h - 1 - y) * row + x * 3;
      file[d] = rgba[s + 2];
      file[d + 1] = rgba[s + 1];
      file[d + 2] = rgba[s];
    }
  }
  return file;
}

const browser = await chromium.launch();
const page = await browser.newPage({ deviceScaleFactor: 1 });
await page.setContent('<!doctype html><body style="margin:0"></body>');

async function raster(svg, size) {
  const r = await page.evaluate(
    async ({ svg, size }) => {
      const img = new Image();
      img.src = 'data:image/svg+xml;base64,' + btoa(unescape(encodeURIComponent(svg)));
      await img.decode();
      const c = document.createElement('canvas');
      c.width = size;
      c.height = size;
      const ctx = c.getContext('2d');
      ctx.drawImage(img, 0, 0, size, size);
      const data = ctx.getImageData(0, 0, size, size).data;
      let bin = '';
      for (let i = 0; i < data.length; i++) bin += String.fromCharCode(data[i]);
      return { png: c.toDataURL('image/png').split(',')[1], rgba: btoa(bin) };
    },
    { svg, size },
  );
  return { size, png: Buffer.from(r.png, 'base64'), rgba: Buffer.from(r.rgba, 'base64') };
}

async function shoot(html, w, h, scale = 1) {
  const p = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: scale });
  await p.setContent(fill(html), { waitUntil: 'load' });
  await p.evaluate(() => document.fonts.ready);
  const png = await p.screenshot({ type: 'png', omitBackground: false });
  const rgba = await p.evaluate(async (b64) => {
    const img = new Image();
    img.src = 'data:image/png;base64,' + b64;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = img.width;
    c.height = img.height;
    c.getContext('2d').drawImage(img, 0, 0);
    const data = c.getContext('2d').getImageData(0, 0, img.width, img.height).data;
    let bin = '';
    for (let i = 0; i < data.length; i++) bin += String.fromCharCode(data[i]);
    return btoa(bin);
  }, png.toString('base64'));
  await p.close();
  return { png, rgba: Buffer.from(rgba, 'base64') };
}

const written = [];
const [mode = 'all', ...args] = process.argv.slice(2);

if (mode === 'all') {
  const icoSizes = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 128, 256];
  const frames = [];
  for (const s of icoSizes) frames.push(await raster(markFor(s), s));
  written.push(out('app/icons/icon.ico', icoFile(frames)));

  const png = async (file, size, svg = markFor(size)) => written.push(out(file, (await raster(svg, size)).png));
  await png('app/icons/32x32.png', 32);
  await png('app/icons/64x64.png', 64);
  await png('app/icons/128x128.png', 128);
  await png('app/icons/128x128@2x.png', 256);
  await png('app/icons/icon.png', 512);
  for (const s of [30, 44, 71, 89, 107, 142, 150, 284, 310]) await png(`app/icons/Square${s}x${s}Logo.png`, s);
  await png('app/icons/StoreLogo.png', 50);

  const icns = [];
  for (const [type, s] of [['ic07', 128], ['ic08', 256], ['ic09', 512], ['ic10', 1024]]) icns.push([type, (await raster(read('mark.svg'), s)).png]);
  written.push(out('app/icons/icon.icns', icnsFile(icns)));

  for (const s of [16, 20, 24, 32]) written.push(out(`app/icons/tray/${s}.png`, (await raster(markFor(s), s)).png));

  written.push(out('web/public/favicon.svg', read('mark.svg')));
  const fav = [];
  for (const s of [16, 32, 48]) fav.push(await raster(markFor(s), s));
  written.push(out('web/public/favicon.ico', icoFile(fav)));
  written.push(out('web/public/apple-touch-icon.png', (await raster(read('mark-square.svg'), 180)).png));

  const header = await shoot(read('templates/installer-header.html'), 150, 57);
  written.push(out('app/installer/header.bmp', bmp24(150, 57, header.rgba)));
  const sidebar = await shoot(read('templates/installer-sidebar.html'), 164, 314);
  written.push(out('app/installer/sidebar.bmp', bmp24(164, 314, sidebar.rgba)));

  written.push(out('docs/media/social-preview.png', (await shoot(read('templates/social.html'), 1280, 640)).png));
  written.push(out('docs/media/banner.png', (await shoot(read('templates/banner.html'), 1280, 320, 2)).png));
} else if (mode === 'readme') {
  const [dir] = args;
  if (!dir) throw new Error('usage: node brand/build.mjs readme <folder written by brand/shots.mjs>');
  const shot = (_, name) => 'data:image/png;base64,' + readFileSync(resolve(dir, `${name}.png`)).toString('base64');
  const pages = [
    ['hero', 'docs/hero.png', 1280, 720],
    ['steps', 'docs/media/steps.png', 1280, 520],
    ['island', 'docs/media/island.png', 1280, 600],
    ['strip', 'docs/media/strip.png', 1280, 520],
    ['phones', 'docs/media/phones.png', 1280, 760],
  ];
  for (const [name, file, w, h] of pages) {
    const html = read(`templates/${name}.html`).replace('{{README}}', read('templates/_readme.css')).replace(/\{\{SHOT:([\w-]+)\}\}/g, shot);
    written.push(out(file, (await shoot(html, w, h, 2)).png));
  }
} else if (mode === 'sheets') {
  const [dir] = args;
  if (!dir) throw new Error('usage: node brand/build.mjs sheets <output folder>');
  const sizes = [16, 20, 24, 32, 48, 64, 128];
  const imgs = {};
  for (const s of sizes) imgs[s] = (await raster(markFor(s), s)).png.toString('base64');
  for (const name of ['sheet-icons', 'sheet-lockups', 'sheet-palette', 'sheet-expressions', 'sheet-dos']) {
    let html = read(`templates/${name}.html`).replace('</style>', 'html,body{overflow:visible}</style>');
    for (const [k, v] of Object.entries(imgs)) html = html.replaceAll(`{{ICON_${k}}}`, `data:image/png;base64,${v}`);
    const p = await browser.newPage({ viewport: { width: 1200, height: 200 }, deviceScaleFactor: 1 });
    await p.setContent(fill(html), { waitUntil: 'load' });
    await p.evaluate(() => document.fonts.ready);
    const full = resolve(dir, `${name}.png`);
    mkdirSync(dirname(full), { recursive: true });
    await p.screenshot({ path: full, fullPage: true });
    await p.close();
    written.push(full);
  }
} else {
  throw new Error(`unknown mode ${mode}: use all, readme or sheets`);
}

await browser.close();
for (const f of written) console.log('wrote', f);
