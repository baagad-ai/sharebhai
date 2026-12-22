import { mkdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { overlapProbe } from "./card-probe.mjs";
import { probe } from "./island-p2-check.mjs";

const MIN_TARGET = 24;
const CARD = '[data-ui="card"]';
const STRIP = '[data-ui="strip"]';
const MISSING_LINE = "That file is no longer on this PC. Delete this item from history.";

const KEEP_IT = /^Keep it/;
const STRIP_TEXT = ["Recent", "Pinned", "All", "Photos and videos", "Files", "Open all", "Send", "Pixel 8 · Here now", "iPhone · Away", "Add another phone"];

const EXPECT = {
  strip: {
    scope: STRIP,
    text: [
      ...STRIP_TEXT,
      "Text",
      "Meet at the east gate at 6. Gate code 4471.",
      "From Pixel 8 · 4 min",
      "Link",
      "instagram.com",
      "From iPhone · 12 min",
      "Photo",
      "beach.jpg · 4.2 MB · iPhone",
      "File",
      "report.pdf",
      "To Pixel 8 · 2.1 of 5.0 MB",
    ],
    names: ["Bhai, Rest", "More", "Send text to your devices"],
    variants: { Cancel: "quiet", Copy: "glass", View: "glass", Send: "primary" },
    roles: ["tablist", "tabpanel", "radiogroup"],
    tabs: ["Recent", "Pinned3"],
    cards: 4,
    cardKinds: ["Text", "Link", "Photo", "File"],
  },
  "strip-failed": {
    scope: STRIP,
    text: ["Couldn't send report.pdf", "Retry", "5.0 MB · To iPhone"],
    names: ["Bhai, Worried", "Bhai, Rest"],
    variants: { Retry: "glass" },
    retry: true,
  },
  "strip-nophone": {
    scope: STRIP,
    text: ["Pair a phone to start sending", "Scan a code with its camera. It takes a minute.", "Add your phone"],
    names: ["Bhai, Sleepy"],
    variants: { "Add your phone": "primary" },
    absent: ["Send text to your devices"],
  },
  "strip-nothing": {
    scope: STRIP,
    text: ["Nothing shared yet", "Copy something on this PC, or send text from a paired phone."],
    names: ["Bhai, Rest"],
  },
  "strip-public": {
    scope: STRIP,
    text: [
      "Phones can't reach this PC",
      "This Wi-Fi is set to Public. Windows asks for your permission once.",
      "Make this network Private",
      "Share anyway",
      "Pixel 8 · Can't connect",
      "iPhone · Can't connect",
    ],
    variants: { "Make this network Private": "primary" },
    absent: ["Away"],
  },
  "strip-files": {
    scope: STRIP,
    steps: ["chip:Files", "wait:700"],
    text: ["No files yet", "Show all to see everything.", "Show all"],
    absent: ["Nothing shared yet"],
    showAll: true,
  },
  "strip-nomatch": {
    scope: STRIP,
    steps: ["search:invoice march", "wait:700"],
    hotkeyHidden: true,
    text: ['Nothing matches "invoice march"', "Try fewer words.", "Clear search"],
    names: ["Bhai, Glance"],
    clear: true,
  },
  "strip-nopinned": {
    scope: STRIP,
    steps: ["tab:Pinned"],
    text: ["Nothing pinned yet", "Use More on a card to pin it."],
    names: ["Bhai, Rest"],
  },
  menu: {
    steps: ["more:photo"],
    popover: true,
    menuItems: ["Show in folder", "Open", "Send to…", "Pin", "Add to board", "Delete"],
    enabled: true,
    keyboard: true,
  },
  "menu-arriving": {
    steps: ["more:file"],
    popover: true,
    menuItems: ["Show in folder", "Open", "Send to…", "Pin", "Add to board", "Delete"],
    disabled: ["Show in folder", "Open", "Send to…"],
    text: ["Open, Show in folder and Send to… work once the file has finished."],
  },
  "menu-send": {
    steps: ["more:file", "item:Send to…"],
    popover: true,
    text: ["Send report.pdf to", "Pixel 8", "iPhone", "waits", "All phones", "Back"],
    absent: ["Away phones say they wait."],
    listbox: true,
  },
  "menu-board": {
    steps: ["more:photo", "item:Add to board"],
    popover: true,
    text: ["Add to board", "Work", "Recipes", "Back", "Save"],
    order: ["Back", "Save"],
    variants: { Save: "primary", Back: "quiet" },
  },
  "menu-delete": {
    steps: ["more:photo", "item:Delete"],
    popover: true,
    text: ["Delete beach.jpg?", "Removes it from history only. Files stay where they are on this PC.", "Keep it", "Yes, delete"],
    role: "alertdialog",
    focus: KEEP_IT,
    escape: "menu",
  },
  bulk: {
    scope: '[data-ui="bulk"]',
    steps: ["pick:0", "shiftpick:2"],
    text: ["3 selected", "Pin", "Add to board", "Delete"],
    names: ["Clear selection"],
    role: "toolbar",
    variants: { Delete: "danger", Pin: "glass" },
    selected: 3,
    noSearch: true,
    clearRestores: true,
  },
  "bulk-delete": {
    scope: '[data-ui="bulk"]',
    steps: ["pick:0", "shiftpick:2", "bulk:Delete"],
    text: ["Delete 3 items from history?", "Files stay on this PC.", "Keep", "Yes, delete 3"],
    role: "alertdialog",
    focus: /^Keep/,
    escape: "bulk",
  },
  look: {
    scope: '[data-ui="look"]',
    text: ["beach.jpg", "From", "iPhone", "Size", "4.2 MB", "When", "Saved in", "Downloads\\sharebhai", "Open", "Show in folder", "Send to", "Pixel 8", "Ready", "waits", "All phones", "Close · Esc"],
    names: ["Bhai, Rest"],
    role: "dialog",
    listbox: true,
    mono: "Downloads\\sharebhai",
    variants: { Open: "primary", "Show in folder": "glass", "Close · Esc": "glass" },
    absent: ["Cancel · Esc"],
  },
  "look-cannot": {
    scope: '[data-ui="look"]',
    steps: ["wait:800"],
    text: ["beach.jpg", "Can't preview this file. Use Open or Show in folder.", "Open", "Show in folder"],
    absent: ["Delete from history", "The file is no longer on this PC"],
    role: "dialog",
    listbox: true,
  },
  "look-plain": {
    scope: '[data-ui="look"]',
    text: ["ZIP", "photos-march.zip", "No preview for this type. Use Open or Show in folder."],
    names: ["Bhai, Rest"],
    role: "dialog",
    listbox: true,
  },
  "look-missing": {
    scope: '[data-ui="look"]',
    steps: ["wait:400"],
    text: [
      "report.pdf",
      "The file is no longer on this PC. Ask the phone to send it again, or delete this item from your history.",
      "Delete from history",
    ],
    names: ["Bhai, Worried", "Bhai, Rest"],
    variants: { "Delete from history": "danger" },
    absent: ["Show in folder", "Send to"],
  },
};

for (const id of ["strip-hover-copy", "strip-hover-tab", "strip-hover-chip", "strip-press-copy", "strip-focus-card", "strip-focus-chip"]) EXPECT[id] = EXPECT.strip;

export const P3_IDS = Object.keys(EXPECT);

export function p3StateIds(webRoot) {
  const source = readFileSync(path.join(webRoot, "src/island/p3States.tsx"), "utf8");
  return [...source.matchAll(/\{ id: "([^"]+)", mode:/g)].map((m) => m[1]);
}

const facts = (scopeSelector) => {
  const shell = document.querySelector(".shell");
  const scope = scopeSelector ? shell.querySelector(scopeSelector) : shell;
  if (!scope) return null;
  const text = (scope.textContent ?? "").replace(/\s+/g, " ");
  return {
    text,
    shellText: (shell.textContent ?? "").replace(/\s+/g, " "),
    buttons: [...scope.querySelectorAll("button")].map((b) => ({ text: (b.textContent ?? "").trim(), variant: b.getAttribute("data-variant") })),
    names: [...scope.querySelectorAll('[role="img"], [aria-label]')].map((e) => e.getAttribute("aria-label") ?? ""),
    roles: [...shell.querySelectorAll("[role]")].map((e) => e.getAttribute("role")),
    tabs: [...scope.querySelectorAll('[role="tab"]')].map((t) => (t.textContent ?? "").trim()),
    cards: scope.querySelectorAll('[data-ui="card"]').length,
    cardKinds: [...scope.querySelectorAll('[data-ui="card-kind"]')].map((k) => (k.textContent ?? "").trim()),
    selected: shell.querySelectorAll('[data-ui="card"][data-selected]').length,
    searchField: shell.querySelectorAll('input[aria-label="Search"]').length,
    mono: [...scope.querySelectorAll("dd[data-mono]")].map((d) => (d.textContent ?? "").trim()),
  };
};

const popoverProbe = ({ min, openerSelector }) => {
  const problems = [];
  const pop = document.querySelector('[data-ui="popover"]');
  const shell = document.querySelector(".shell");
  if (!pop) return ["no popover is open"];
  const sr = shell.getBoundingClientRect();
  const pr = pop.getBoundingClientRect();
  if (pr.left < sr.left - 0.5 || pr.right > sr.right + 0.5 || pr.top < sr.top - 0.5 || pr.bottom > sr.bottom + 0.5) {
    problems.push(`the popover sticks out of the island shape (${Math.round(pr.left)},${Math.round(pr.top)} ${Math.round(pr.width)}x${Math.round(pr.height)})`);
  }
  const opener = document.querySelector(openerSelector);
  if (opener) {
    const o = opener.getBoundingClientRect();
    const hit = Math.min(o.right, pr.right) - Math.max(o.left, pr.left) > 1 && Math.min(o.bottom, pr.bottom) - Math.max(o.top, pr.top) > 1;
    if (hit) problems.push("the popover covers the More button that opened it");
  }
  const name = (el) => el.getAttribute("aria-label") || (el.textContent ?? "").trim();
  const controls = [...pop.querySelectorAll('button, input, [role="menuitem"], [role="option"]')].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.width > 1 && r.height > 1;
  });
  const meets = (a, b) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1;
  for (const el of controls) {
    const r = el.getBoundingClientRect();
    if (r.width < min - 0.5 || r.height < min - 0.5) problems.push(`${el.tagName.toLowerCase()} "${name(el).slice(0, 24)}" is ${Math.round(r.width)}x${Math.round(r.height)}, under ${min}x${min}`);
    if (!name(el) && !el.getAttribute("aria-labelledby")) problems.push(`${el.tagName.toLowerCase()} has no accessible name`);
    if (r.left < pr.left - 0.5 || r.right > pr.right + 0.5 || r.bottom > pr.bottom + 0.5 || r.top < pr.top - 0.5) {
      problems.push(`"${name(el).slice(0, 24)}" sticks out of the popover`);
    }
  }
  for (let i = 0; i < controls.length; i++) {
    for (let j = i + 1; j < controls.length; j++) {
      const a = controls[i];
      const b = controls[j];
      if (a.contains(b) || b.contains(a)) continue;
      if (meets(a.getBoundingClientRect(), b.getBoundingClientRect())) problems.push(`"${name(a).slice(0, 20)}" overlaps "${name(b).slice(0, 20)}"`);
    }
  }
  const walker = document.createTreeWalker(pop, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!node.nodeValue.trim()) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    for (const r of range.getClientRects()) {
      if (r.width < 0.5 || r.height < 0.5) continue;
      if (r.right > pr.right + 1 || r.left < pr.left - 1) problems.push(`text "${node.nodeValue.trim().slice(0, 24)}" runs outside the popover`);
      for (const c of controls) {
        if (c.contains(node.parentElement)) continue;
        if (meets(r, c.getBoundingClientRect())) problems.push(`text "${node.nodeValue.trim().slice(0, 24)}" overlaps "${name(c).slice(0, 20)}"`);
      }
    }
  }
  return problems;
};

async function run(page, step) {
  const [kind, ...rest] = step.split(":");
  const arg = rest.join(":");
  switch (kind) {
    case "wait":
      await page.waitForTimeout(Number(arg));
      break;
    case "tab":
      await page.locator('[role="tab"]', { hasText: arg }).click();
      break;
    case "search":
      await page.locator('input[aria-label="Search history"]').fill(arg);
      break;
    case "more": {
      const card = page.locator(`${CARD}[data-kind="${arg}"]`).first();
      await card.scrollIntoViewIfNeeded();
      await card.locator("[aria-haspopup]").click();
      await page.waitForTimeout(250);
      break;
    }
    case "item":
      await page.locator('[role="menuitem"]', { hasText: arg }).click();
      await page.waitForTimeout(250);
      break;
    case "chip":
      await page.locator("button", { hasText: new RegExp("^" + arg + "$") }).first().click();
      break;
    case "pick":
      await page.locator('[data-ui="card-pick"]').nth(Number(arg)).click();
      break;
    case "shiftpick":
      await page.locator('[data-ui="card-pick"]').nth(Number(arg)).click({ modifiers: ["Shift"] });
      await page.waitForTimeout(200);
      break;
    case "bulk":
      await page.locator('[data-ui="bulk"] button', { hasText: new RegExp(`^${arg}$`) }).click();
      await page.waitForTimeout(250);
      break;
    default:
      throw new Error(`unknown step ${step}`);
  }
}

async function focusFacts(page) {
  return page.evaluate(() => {
    const el = document.activeElement;
    return { ring: el ? getComputedStyle(el).boxShadow : "none", text: (el?.textContent ?? "").trim(), inDialog: !!el?.closest('[role="alertdialog"]'), role: el?.getAttribute("role") ?? "" };
  });
}

async function checkMenuKeyboard(page, failures, label) {
  const more = page.locator(`${CARD}[data-kind="photo"] [aria-haspopup]`).first();
  await page.keyboard.press("Escape");
  await page.waitForTimeout(150);
  if ((await page.locator('[role="menu"]').count()) !== 0) failures.push(`${label}: Escape did not close the menu`);
  const back = await page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? "");
  if (back !== "More") failures.push(`${label}: Escape did not return focus to More (focus is on "${back}")`);
  await page.keyboard.press("Enter");
  await page.waitForTimeout(250);
  const menu = page.locator('[role="menu"]');
  if ((await menu.count()) !== 1) {
    failures.push(`${label}: Enter on More did not open one menu`);
    return;
  }
  const items = await menu.locator('[role="menuitem"]').count();
  if (items < 5) failures.push(`${label}: the menu has ${items} menu items, expected at least 5`);
  const first = await focusFacts(page);
  if (first.role !== "menuitem") failures.push(`${label}: opening the menu did not focus a menu item (focus is on a ${first.role || "non-item"})`);
  const names = [];
  for (let i = 0; i < 2; i++) {
    names.push((await focusFacts(page)).text);
    await page.keyboard.press("ArrowDown");
  }
  if (names[0] === names[1]) failures.push(`${label}: ArrowDown did not move through the menu`);
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowUp");
  const wrapped = (await focusFacts(page)).text;
  if (!/Delete/.test(wrapped)) failures.push(`${label}: ArrowUp from the first item did not wrap to the last (focus is on "${wrapped}")`);
  await page.keyboard.press("Escape");
  await page.waitForTimeout(150);
  await more.evaluate((el) => el.blur());
}

async function checkRingOnTab(page, scope, failures, label) {
  await page.evaluate(() => document.activeElement?.blur?.());
  for (let i = 0; i < 4; i++) {
    await page.keyboard.press("Tab");
    const state = await page.evaluate((sel) => {
      const el = document.activeElement;
      if (!el || el === document.body) return "nothing";
      const inside = !!el.closest(sel);
      const s = getComputedStyle(el);
      const ring = (s.boxShadow && s.boxShadow !== "none") || (s.outlineStyle !== "none" && parseFloat(s.outlineWidth) > 0);
      const inner = el.closest("[data-ui]");
      const innerRing = inner ? getComputedStyle(inner).boxShadow !== "none" : false;
      return inside ? (ring || innerRing ? "ok" : `${el.tagName.toLowerCase()} "${(el.textContent ?? "").trim().slice(0, 24)}" shows no focus ring`) : "outside";
    }, scope);
    if (state === "ok") return;
    if (state !== "outside" && state !== "nothing") {
      failures.push(`${label}: ${state}`);
      return;
    }
  }
  failures.push(`${label}: Tab never reached a control inside ${scope}`);
}

function check(id, expect, f, failures, label) {
  const bad = (m) => failures.push(`${label}: ${m}`);
  if (!f) return bad(`nothing found at ${expect.scope}`);
  const hay = expect.popover ? f.shellText : f.text;
  for (const t of expect.text ?? []) if (!hay.includes(t)) bad(`missing text "${t}"`);
  for (const t of expect.absent ?? []) if (hay.includes(t)) bad(`should not show "${t}"`);
  for (const n of expect.names ?? []) if (!f.names.some((x) => x.includes(n))) bad(`missing accessible name "${n}"`);
  if (expect.role && !f.roles.includes(expect.role)) bad(`missing role ${expect.role}`);
  for (const r of expect.roles ?? []) if (!f.roles.includes(r)) bad(`missing role ${r}`);
  if (expect.listbox && !f.roles.includes("listbox")) bad("the target list is not a listbox");
  for (const [text, variant] of Object.entries(expect.variants ?? {})) {
    const b = f.buttons.find((x) => x.text === text || x.text.includes(text));
    if (!b || b.variant !== variant) bad(`button "${text}" is ${b?.variant ?? "missing"}, expected ${variant}`);
  }
  if (expect.order) {
    const at = expect.order.map((t) => f.buttons.findIndex((b) => b.text === t));
    if (at.some((i) => i < 0) || at.some((v, i) => i > 0 && v < at[i - 1])) bad(`buttons are not in the order ${expect.order.join(", ")}`);
  }
  if (expect.tabs && JSON.stringify(f.tabs) !== JSON.stringify(expect.tabs)) bad(`tabs read ${JSON.stringify(f.tabs)}, expected ${JSON.stringify(expect.tabs)}`);
  if (expect.cards !== undefined && f.cards !== expect.cards) bad(`${f.cards} cards, expected ${expect.cards}`);
  if (expect.cardKinds && JSON.stringify(f.cardKinds) !== JSON.stringify(expect.cardKinds)) bad(`card kinds read ${JSON.stringify(f.cardKinds)}, expected ${JSON.stringify(expect.cardKinds)}`);
  if (expect.selected !== undefined && f.selected !== expect.selected) bad(`${f.selected} cards selected, expected ${expect.selected}`);
  if (expect.noSearch && f.searchField !== 0) bad("the search row is still there while the toolbar is shown");
  if (expect.mono && !f.mono.includes(expect.mono)) bad(`the folder is not in mono (found ${JSON.stringify(f.mono)})`);
  if (f.shellText.includes("undefined") || f.shellText.includes("NaN")) bad("the text contains undefined or NaN");
}

export async function checkIslandP3(browser, base, webRoot, failures, size) {
  const ids = p3StateIds(webRoot);
  for (const id of P3_IDS) if (!ids.includes(id)) failures.push(`island p3 ${id}: no such state in src/island/p3States.tsx`);
  for (const id of ids) if (!P3_IDS.includes(id)) failures.push(`island p3 ${id}: state has no expectations in scripts/island-p3-check.mjs`);
  const outDir = process.env.ISLAND_P3_PNG_DIR;
  if (outDir) mkdirSync(outDir, { recursive: true });
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, colorScheme: "dark" });
  const page = await context.newPage();
  let frames = 0;
  for (const id of ids) {
    const expect = EXPECT[id];
    if (!expect) continue;
    const label = `island p3 ${id}, ${size[0]}px`;
    await page.goto(`${base}/island-preview.html?view=p3&state=${id}`);
    await page.waitForSelector(".shell .in > *");
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(700);
    try {
      for (const step of expect.steps ?? []) await run(page, step);
    } catch (error) {
      failures.push(`${label}: could not follow the steps (${String(error.message).split("\n")[0]})`);
      continue;
    }
    await page.waitForTimeout(300);
    frames++;
    check(id, expect, await page.evaluate(facts, expect.scope), failures, label);
    if (expect.popover) {
      for (const p of await page.evaluate(popoverProbe, { min: MIN_TARGET, openerSelector: `${CARD} [aria-expanded="true"]` })) failures.push(`${label}: ${p}`);
    } else {
      for (const p of await page.evaluate(probe, { min: MIN_TARGET, scope: expect.scope })) failures.push(`${label}: ${p}`);
    }
    if (expect.popover) {
      const open = page.locator(`${CARD}:has([aria-expanded="true"])`).first();
      for (const p of await open.evaluate(overlapProbe)) failures.push(`${label}: card with the menu open: ${p}`);
    }
    if (expect.enabled) {
      const off = await page.locator('[role="menuitem"][aria-disabled="true"]').count();
      if (off !== 0) failures.push(`${label}: ${off} menu items are disabled on a finished file`);
    }
    for (const name of expect.disabled ?? []) {
      const item = page.locator('[role="menuitem"]', { hasText: name });
      if ((await item.getAttribute("aria-disabled")) !== "true") failures.push(`${label}: "${name}" should be disabled while the file arrives`);
    }
    if (expect.menuItems) {
      const got = await page.locator('[role="menuitem"]').allTextContents();
      if (JSON.stringify(got.map((t) => t.trim())) !== JSON.stringify(expect.menuItems)) failures.push(`${label}: menu items read ${JSON.stringify(got)}, expected ${JSON.stringify(expect.menuItems)}`);
    }
    if (expect.focus) {
      const f = await focusFacts(page);
      if (!f.inDialog) failures.push(`${label}: the confirm is not an alertdialog with focus inside`);
      if (!f.ring || f.ring === "none") failures.push(label + ": the focused safe choice has no visible focus ring");
      if (!expect.focus.test(f.text)) failures.push(`${label}: the confirm focuses "${f.text}", it must focus the safe choice`);
    }
    if (expect.keyboard) await checkMenuKeyboard(page, failures, label);
    if (expect.retry) await checkRetry(page, failures, label);
    if (expect.hotkeyHidden) await checkHotkeyHidden(page, failures, label);
    if (expect.clear) await checkClear(page, failures, label);
    if (expect.showAll) await checkShowAll(page, failures, label);
    if (expect.escape) await checkEscape(page, expect.escape, failures, label);
    if (expect.clearRestores) await checkClearSelection(page, failures, label);
    if (!expect.popover && !expect.escape && !expect.clearRestores) await checkRingOnTab(page, expect.scope ?? ".shell", failures, label);
    if (outDir) await snap(page, outDir, id, size);
  }
  await context.close();
  return frames;
}

async function snap(page, outDir, id, size) {
  await page.reload();
  await page.waitForSelector(".shell .in > *");
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(700);
  const expect = EXPECT[id];
  for (const step of expect.steps ?? []) await run(page, step);
  await page.waitForTimeout(400);
  await page.mouse.move(0, 0);
  const box = await page.locator(".shell").boundingBox();
  const pad = 28;
  const x = Math.max(0, box.x - pad);
  const y = Math.max(0, box.y - pad);
  await page.screenshot({
    path: path.join(outDir, `p3-${id}.png`),
    clip: { x, y, width: Math.min(size[0] - x, box.width + pad * 2), height: Math.min(size[1] - y, box.height + pad * 2) },
  });
}

async function checkRetry(page, failures, label) {
  await page.locator(`${CARD}`, { hasText: "Couldn't send" }).locator("button", { hasText: "Retry" }).click();
  await page.waitForTimeout(300);
  const status = await page.locator(`${CARD}`, { hasText: "Couldn't send" }).locator('[role="status"]').textContent();
  if (!(status ?? "").includes(MISSING_LINE)) failures.push(`${label}: Retry did not show the server's line (status reads "${status}")`);
}

async function checkClear(page, failures, label) {
  await page.locator("button", { hasText: "Clear search" }).click();
  await page.waitForTimeout(400);
  const value = await page.locator('input[aria-label="Search history"]').inputValue();
  if (value !== "") failures.push(`${label}: Clear search did not clear the search field`);
  if ((await page.locator(CARD).count()) === 0) failures.push(`${label}: Clear search did not bring the cards back`);
}

async function checkShowAll(page, failures, label) {
  await page.locator("button", { hasText: "Show all" }).click();
  await page.waitForTimeout(400);
  if ((await page.locator(CARD).count()) === 0) failures.push(label + ": Show all did not bring the cards back");
}

async function checkHotkeyHidden(page, failures, label) {
  const kbd = await page.locator("kbd", { hasText: "/" }).count();
  if (kbd !== 0) failures.push(label + ": the / hint still shows while the search field has text");
}

async function checkEscape(page, kind, failures, label) {
  await page.keyboard.press("Escape");
  await page.waitForTimeout(200);
  if ((await page.locator('[role="alertdialog"]').count()) !== 0) failures.push(`${label}: Escape did not cancel the delete confirm`);
  if (kind === "menu" && (await page.locator('[role="menu"]').count()) !== 1) failures.push(`${label}: Escape on the confirm should step back to the menu`);
}

async function checkClearSelection(page, failures, label) {
  await page.locator('button[aria-label="Clear selection"]').click();
  await page.waitForTimeout(200);
  if ((await page.locator('[data-ui="bulk"]').count()) !== 0) failures.push(`${label}: Clear selection did not remove the toolbar`);
  if ((await page.locator('input[aria-label="Search"]').count()) !== 1) failures.push(`${label}: the search row did not come back`);
}
