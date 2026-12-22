import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '../web/node_modules/playwright/index.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const web = join(root, 'web');
const vite = join(web, 'node_modules', 'vite', 'bin', 'vite.js');
const [dir] = process.argv.slice(2);
if (!dir) throw new Error('usage: node brand/shots.mjs <output folder>');
const outDir = resolve(dir);
const site = join(outDir, 'site');
mkdirSync(outDir, { recursive: true });

const SAMPLE = {
  'Meet at the east gate at 6. Gate code 4471.': 'Meet at the cafe at 6 pm',
  'Meet at the east gate at 6.': 'Meet at the cafe at 6 pm',
  'Wi-Fi password for the studio: blue-heron-42': 'Train leaves 06:40 from platform 2',
  'instagram.com': 'example.com',
  '/p/C9xQ2-travel-reel': '/weekend-in-goa',
};

const ISLAND = 'html, body { background: transparent !important; } .shade { display: none !important; } .shell { top: 28px !important; }';
const SHOTS = [
  ...['rest', 'glance', 'busy-one', 'happy', 'peek-text', 'peek-pair', 'drop'].map((state) => ({ name: state, path: `island-preview.html?view=p2&state=${state}`, size: [1280, 800], pick: '.shell', css: ISLAND })),
  { name: 'strip', path: 'island-preview.html?view=p3&state=strip', size: [1280, 800], pick: '.shell', css: ISLAND, sample: { 'beach.jpg': 'dosa.jpg' } },
  { name: 'panel', path: 'island-preview.html?view=p4&state=everything', size: [1280, 800], pick: '.shell', css: ISLAND, sample: { 'beach.jpg': 'cafe.jpg', 'trail.jpg': 'beach.jpg', '48': '7' } },
  { name: 'setup-qr', path: 'setup-preview.html?row=s8', size: [1280, 800], pick: '.shell.s-setup' },
  ...['f1', 'f3', 'f8'].map((state) => ({ name: `phone-${state}`, path: `phone-preview.html?state=${state}`, size: [390, 844] })),
];

const built = spawnSync(process.execPath, [vite, 'build', '--mode', 'layout', '--outDir', site, '--emptyOutDir'], { cwd: web, stdio: 'inherit' });
if (built.status !== 0) throw new Error('the preview pages did not build');

const base = 'http://sharebhai.localhost/';
const browser = await chromium.launch();
try {
  await Promise.all(
    SHOTS.map(async ({ name, path, size: [width, height], pick, css, sample }) => {
      const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 2, colorScheme: 'dark' });
      await page.route(`${base}**`, (route) => route.fulfill({ path: join(site, decodeURIComponent(new URL(route.request().url()).pathname)) }));
      await page.goto(base + path);
      if (css) await page.addStyleTag({ content: css });
      await page.waitForSelector(pick ?? '#root > *');
      await page.evaluate(() => document.fonts.ready);
      await page.waitForLoadState('networkidle');
      await page.waitForTimeout(900);
      await page.evaluate((words) => {
        document.activeElement?.blur?.();
        const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
        const pattern = new RegExp(Object.keys(words).sort((a, b) => b.length - a.length).map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|'), 'g');
        while (walk.nextNode()) walk.currentNode.data = walk.currentNode.data.replace(pattern, (w) => words[w]);
      }, { ...SAMPLE, ...sample });
      await page.mouse.move(0, 0);
      const target = pick ? page.locator(pick).first() : page;
      writeFileSync(join(outDir, `${name}.png`), await target.screenshot({ omitBackground: true, animations: 'disabled', caret: 'hide' }));
      await page.close();
      console.log('wrote', join(dir, `${name}.png`));
    }),
  );
} finally {
  await browser.close();
}
