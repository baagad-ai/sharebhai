import { mkdirSync, readFileSync } from "node:fs";
import path from "node:path";

const MIN_TARGET = 24;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const SETTING_ERROR = "Windows did not accept the change. Try again, or turn it on in Settings \u203a Apps \u203a Startup.";

const keptUntil = () => {
  const d = new Date();
  d.setHours(0, 0, 0, 0);
  d.setDate(d.getDate() + 30);
  return `Until ${d.getDate()} ${MONTHS[d.getMonth()]}, or the newest 2,000`;
};

const NAV_TEXT = ["Clipboard", "Everything", "Pinned", "Files", "Received", "Sent", "Moving now", "Boards", "Trip to Goa", "Recipes", "Phones", "Paired", "Add a phone", "This PC", "Security", "Settings", "Close · Esc"];

const EXPECT = {
  everything: {
    steps: ["card:beach.jpg"],
    text: [
      ...NAV_TEXT,
      "All",
      "Text",
      "Links",
      "Photos and videos",
      "Files",
      "7 items",
      "On the shelf",
      "Today",
      "Yesterday",
      "invoice-0412.pdf",
      "instagram.com",
      "Meet at the east gate at 6. Gate code 4471.",
      "beach.jpg",
      "From",
      "iPhone",
      "When",
      "Size",
      "4.2 MB",
      "Kept",
      "View",
      "Pin",
      "Unpinned items are kept for 30 days or the newest 2,000. Pins stay.",
      "Kept on the shelf · choose a phone",
      "To Pixel 8 · 5.0 MB",
    ],
    dynamic: () => [keptUntil()],
    names: ["sharebhai", "More"],
    placeholder: "Search everything you have copied or shared",
    variants: { View: "primary", Pin: "glass" },
    landmarks: ["Sections", "Details"],
    checks: ["chips", "shelf", "received-no-chips", "pick-label", "show-older", "failed-search"],
  },
  empty: {
    text: ["Everything", "0 items", "Nothing to show", "What you copy or share appears here, and opens in full.", "Add your phone", "Open Phones", "Pick something to see it in full."],
    names: ["Bhai, Sleepy"],
    variants: { "Add your phone": "primary", "Open Phones": "glass" },
    absent: ["Nothing to show Nothing to show"],
    checks: ["empty-actions", "empty-no-counts"],
  },
  phones: {
    steps: ["nav:Paired"],
    text: [
      "Phones",
      "Pixel 8 here now, iPhone away",
      "Open on your Wi-Fi",
      "Phones on the same Wi-Fi reach this PC at 192.168.1.24.",
      "Pixel 8",
      "Here now",
      "Secured",
      "iPhone",
      "Away",
      "Not secured",
      "Add a phone",
      "Scan a code with its camera",
      "A phone shows Away until sharebhai is open on it and it is on this Wi-Fi.",
      "Right now",
      "sharebhai is open on it",
      "Connection",
      "Private address with HTTPS",
      "Paired",
      "8 Dec 2026",
      "Recent from Pixel 8",
      "Meet at the east gate at 6. Gate code 4471.",
      "Rename",
      "Remove this phone",
    ],
    absent: [":8787", "8 December"],
    names: ["Bhai, Rest", "Bhai, Sleepy"],
    variants: { Rename: "quiet", "Remove this phone": "danger" },
    landmarks: ["Pixel 8"],
    order: ["Open on your Wi-Fi", "Scan a code with its camera"],
    checks: ["pick-phone"],
  },
  "phone-edit": {
    steps: ["nav:Paired", "tile:iPhone", "btn:Rename"],
    text: [
      "Name this phone",
      "Save",
      "Cancel",
      "Not secured",
      "It uses plain HTTP, so anyone on your Wi-Fi could read what it sends.",
      "Secure this phone",
      "Open sharebhai on the phone and tap the status at the top.",
      "Tap Secure this device.",
      "Check it shows 7F3A 91C2 0B5E 44D8",
    ],
    variants: { Save: "primary", Cancel: "quiet" },
    absent: ["Right now", "Recent from"],
    landmarks: ["iPhone"],
    checks: ["rename"],
  },
  "phone-remove": {
    steps: ["nav:Paired", "tile:iPhone", "btn:Remove this phone"],
    text: ["Remove iPhone?", "It will need to scan the code on this PC again to reconnect.", "Keep", "Remove"],
    variants: { Keep: "glass", Remove: "danger-solid" },
    role: "alertdialog",
    focus: /^Keep$/,
    ring: true,
    checks: ["remove-escape", "plain-confirm"],
  },
  "phones-none": {
    steps: ["nav:Paired"],
    text: [
      "Phones",
      "No phones yet",
      "Wi-Fi sharing is off",
      "Phones can't reach this PC until you turn it on in Settings.",
      "Open Settings",
      "Add a phone",
      "Scan a code with its camera",
      "No phones yet. Add one: it scans a code from this PC with its camera.",
    ],
    absent: ["Remove this phone", "Recent from"],
    names: ["Bhai, Sleepy"],
    variants: { "Open Settings": "glass" },
    noAside: true,
    checks: ["open-settings"],
  },
  security: {
    steps: ["nav:Security", "wait:300"],
    text: [
      "Security",
      "1 of 2 phones secured",
      "This PC's fingerprint",
      "A phone shows the same four groups when it is talking to this PC and nothing in between.",
      "7F3A",
      "91C2",
      "0B5E",
      "44D8",
      "Show the full fingerprint",
      "Phones",
      "Pixel 8",
      "Secured: uses the private address with HTTPS",
      "iPhone",
      "Uses plain HTTP until you secure it",
      "Secure this phone",
      "Why secure a phone",
      "On plain HTTP, anyone on your Wi-Fi could read what you send. Securing installs this PC's own certificate on the phone, so only this PC can read it. Nothing goes to the internet.",
      "Certificate",
      "Made",
      "Every secured phone will need to secure again.",
      "8 Dec 2026",
      "https://192.168.1.24:8443",
      "Secured phones use this address. The others use plain HTTP until you secure them.",
      "Copy address",
      "Advanced",
    ],
    absent: ["How to secure it"],
    variants: { "Secure this phone": "primary", "Copy address": "glass" },
    landmarks: ["Certificate"],
    chip: "Secured",
    checks: ["secure-phone", "full-fingerprint", "secure-failed"],
  },
  "security-new": {
    steps: ["nav:Security", "wait:300", "summary:Advanced", "btn:Make a new certificate"],
    text: ["Make a new certificate?", "Every secured phone will need to secure again.", "Keep this one", "Make new"],
    variants: { "Keep this one": "glass", "Make new": "danger-solid" },
    role: "alertdialog",
    focus: /^Keep this one$/,
    ring: true,
    checks: ["certificate-escape", "plain-confirm"],
  },
  settings: {
    steps: ["nav:Settings"],
    text: [
      "Settings",
      "Saved as you change them",
      "Island and Bhai",
      "Show Bhai",
      "The face on the island. Off shows the last item instead.",
      "Bhai's energy",
      "Still is used when Windows reduces motion.",
      "Lively",
      "Calm",
      "Still",
      "Rotating line",
      "What the island shows beside Bhai, one at a time.",
      "Last item",
      "Phones here",
      "Tips",
      "Today",
      "Clipboard",
      "Send PC copies to phones",
      "Put phone text on this PC's clipboard",
      "Windows",
      "Start with Windows",
      "Share from the right-click menu",
      "Wi-Fi sharing",
      "Phones on this Wi-Fi can reach this PC.",
      "Files",
      "Save received files in",
      "C:\\Users\\Priya\\Downloads\\sharebhai",
      "Change",
      "Largest file a phone may send",
      "100 MB",
      "4 GB",
      "No limit",
      "History",
      "Keep unpinned items for",
      "7 days",
      "365 days",
      "Keep at most",
      "500 items",
      "2,000 items",
      "10,000 items",
      "On this PC",
      "Saved items",
      "On the shelf",
      "Boards",
      "Clear unpinned items",
    ],
    absent: ["Wi-Fi sharing is off"],
    variants: { Change: "glass", "Clear unpinned items": "danger" },
    landmarks: ["On this PC"],
    chip: "On",
    switches: ["Show Bhai", "Send PC copies to phones", "Put phone text on this PC's clipboard", "Start with Windows", "Share from the right-click menu"],
    groups: { "Bhai's energy": 3, "Largest file a phone may send": 4, "Keep unpinned items for": 4, "Keep at most": 3 },
    checkboxes: ["Last item", "Phones here", "Tips", "Today"],
    scrollProbe: true,
    tall: true,
    checks: ["saves", "last-write-wins"],
  },
  "settings-clear": {
    steps: ["nav:Settings", "btn:Clear unpinned items"],
    tall: true,
    text: ["Delete 45 items from history?", "Files stay where they are on this PC. This cannot be undone.", "Keep them", "Delete 45"],
    variants: { "Keep them": "glass", "Delete 45": "danger-solid" },
    role: "alertdialog",
    focus: /^Keep them$/,
    ring: true,
    checks: ["clear-escape", "clear-once", "plain-confirm"],
  },
  "settings-states": {
    steps: ["nav:Settings"],
    text: [
      "Wi-Fi sharing is off",
      "Phones can't reach this PC. Windows may ask once to allow sharebhai on private networks.",
      "Turn on",
      SETTING_ERROR,
    ],
    variants: { "Turn on": "primary" },
    scrollProbe: true,
    tall: true,
    checks: ["error-under-row", "turn-on-public", "public-banner"],
  },
  "public-blocked": {
    steps: [],
    text: ["Phones can't reach this PC", "This Wi-Fi is set to Public. Windows asks for your permission once.", "Make this network Private", "Share anyway"],
    variants: { "Make this network Private": "primary", "Close · Esc": "glass" },
    absent: ["Open Phones"],
    checks: ["settings-dot", "public-fix", "addphone-no-aside"],
  },
  "phones-public": {
    steps: ["nav:Paired"],
    text: ["Phones can't reach this PC", "This Wi-Fi is set to Public. Windows asks for your permission once.", "Make this network Private", "Share anyway"],
    variants: { "Make this network Private": "primary" },
    absent: ["Open on your Wi-Fi", "Phones can't reach this PC right now"],
    checks: ["settings-dot"],
  },
  "settings-public-blocked": {
    steps: ["nav:Settings"],
    tall: true,
    text: [
      "Phones can't reach this PC",
      "Make this network Private",
      "Share here anyway",
      "Others on this Wi-Fi can find this PC. New phones still need your OK here.",
    ],
    variants: { "Make this network Private": "primary" },
    absent: ["Turn on", "Wi-Fi sharing is off"],
  },
  "settings-public-chosen": {
    steps: ["nav:Settings"],
    tall: true,
    text: [
      "Wi-Fi sharing",
      "Sharing on a Public network, as you chose. Set this network to Private in Windows Settings when you can.",
      "Stop sharing on Public networks",
    ],
    checks: ["public-chosen"],
  },
  "settings-nothing": {
    steps: ["nav:Settings"],
    tall: true,
    text: ["Nothing to clear. Pinned items are never cleared."],
    absent: ["Clear unpinned items"],
  },
  bulk: {
    steps: ["pick:0", "shiftpick:2"],
    text: ["3 selected", "Pin", "Add to board", "Delete", "Use the toolbar above to pin them, add them to a board or delete them."],
    names: ["Clear selection"],
    variants: { Delete: "danger", Pin: "glass" },
    absent: ["Kept"],
    checks: ["bulk-wide-confirm", "bulk-keyboard", "bulk-filter", "bulk-focus", "bulk-once", "bulk-clear"],
  },
};

EXPECT.moving = {
  steps: ["nav:Moving now"],
  text: ["Moving now", "clip.mp4", "report.pdf", "To Pixel 8"],
  checks: ["moving-search"],
};

export const P4_IDS = Object.keys(EXPECT);

export function p4StateIds(webRoot) {
  const source = readFileSync(path.join(webRoot, "src/island/p4States.tsx"), "utf8");
  return [...source.matchAll(/\{\s*id: "([^"]+)",\s*render:/g)].map((m) => m[1]);
}

const SHELL = ".shell";

const facts = () => {
  const shell = document.querySelector(".shell");
  const shown = (el) => {
    const r = el.getBoundingClientRect();
    return r.width > 1 && r.height > 1;
  };
  return {
    text: (shell.textContent ?? "").replace(/\s+/g, " "),
    buttons: [...shell.querySelectorAll("button")].filter(shown).map((b) => ({ text: (b.textContent ?? "").trim(), variant: b.getAttribute("data-variant"), disabled: b.disabled })),
    names: [...shell.querySelectorAll("[aria-label]")].map((e) => e.getAttribute("aria-label") ?? ""),
    roles: [...shell.querySelectorAll("[role]")].map((e) => e.getAttribute("role")),
    landmarks: [...shell.querySelectorAll("aside, nav")].map((e) => e.getAttribute("aria-label") ?? ""),
    asides: shell.querySelectorAll("aside").length,
    chips: [...shell.querySelectorAll('[data-ui="chip"]')].map((c) => (c.textContent ?? "").trim()),
    switches: [...shell.querySelectorAll('input[role="switch"]')].map((i) => ({ name: i.closest("label")?.textContent?.trim() ?? "", checked: i.checked })),
    groups: [...shell.querySelectorAll("fieldset")].map((f) => ({ name: f.querySelector("legend")?.textContent ?? f.getAttribute("aria-label") ?? "", radios: f.querySelectorAll('input[type="radio"]').length })),
    checkboxes: [...shell.querySelectorAll('input[type="checkbox"]:not([role="switch"])')].map((i) => i.closest("label")?.textContent?.trim() ?? ""),
    cards: shell.querySelectorAll('[data-ui="card"]').length,
    selected: shell.querySelectorAll('[data-ui="card"][data-selected]').length,
    searchField: shell.querySelectorAll('input[aria-label="Search"]').length,
    placeholder: shell.querySelector('input[aria-label="Search"]')?.getAttribute("placeholder") ?? "",
  };
};

const panelProbe = ({ min }) => {
  const problems = [];
  const shell = document.querySelector(".shell");
  const sr = shell.getBoundingClientRect();
  const visibleRect = (el) => {
    let r = el.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) return null;
    const s = getComputedStyle(el);
    if (s.visibility === "hidden" || s.display === "none") return null;
    for (let n = el.parentElement; n && n !== document.body; n = n.parentElement) {
      const o = getComputedStyle(n);
      if (n === shell || o.overflowX !== "visible" || o.overflowY !== "visible") {
        const c = n.getBoundingClientRect();
        const left = Math.max(r.left, c.left);
        const right = Math.min(r.right, c.right);
        const top = Math.max(r.top, c.top);
        const bottom = Math.min(r.bottom, c.bottom);
        if (right - left < 1 || bottom - top < 1) return null;
        r = { left, right, top, bottom, width: right - left, height: bottom - top };
      }
    }
    return r;
  };
  const name = (el) => {
    const label = el.getAttribute("aria-label");
    if (label) return label.trim();
    const by = el.getAttribute("aria-labelledby");
    if (by) return by.split(/\s+/).map((id) => document.getElementById(id)?.textContent ?? "").join(" ").trim();
    if (el instanceof HTMLInputElement) return (el.labels?.[0]?.textContent ?? "").trim();
    return (el.textContent ?? "").trim();
  };
  const describe = (el) => `${el.tagName.toLowerCase()} "${name(el).slice(0, 30)}"`;
  const controls = [...shell.querySelectorAll('button, input, [role="img"], [data-ui="chip"], summary')]
    .map((el) => ({ el, r: visibleRect(el) }))
    .filter((c) => c.r);
  for (const { el, r } of controls) {
    if (r.left < sr.left - 0.5 || r.right > sr.right + 0.5 || r.top < sr.top - 0.5 || r.bottom > sr.bottom + 0.5) problems.push(`${describe(el)} sticks out of the island shape`);
  }
  const targets = controls.filter(({ el }) => el.matches("button, input, summary"));
  for (const { el, r } of targets) {
    const full = el.getBoundingClientRect();
    const own = el instanceof HTMLInputElement && el.type !== "text" ? el.closest("label")?.getBoundingClientRect() ?? full : full;
    if (own.width < min - 0.5 || own.height < min - 0.5) problems.push(`${describe(el)} is ${Math.round(own.width)}x${Math.round(own.height)}, under ${min}x${min}`);
    if (!name(el)) problems.push(`${el.tagName.toLowerCase()} has no accessible name`);
    void r;
  }
  const meets = (a, b) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1;
  const hit = controls.filter(({ el }) => !(el instanceof HTMLInputElement && el.type !== "text"));
  for (let i = 0; i < hit.length; i++) {
    for (let j = i + 1; j < hit.length; j++) {
      const a = hit[i].el;
      const b = hit[j].el;
      if (a.contains(b) || b.contains(a)) continue;
      if (meets(hit[i].r, hit[j].r)) problems.push(`${describe(a)} overlaps ${describe(b)}`);
    }
  }
  const walker = document.createTreeWalker(shell, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!node.nodeValue.trim()) continue;
    const parent = node.parentElement;
    if (!parent) continue;
    const pr = visibleRect(parent);
    if (!pr) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    for (const raw of range.getClientRects()) {
      if (raw.width < 0.5 || raw.height < 0.5) continue;
      const r = { left: Math.max(raw.left, pr.left), right: Math.min(raw.right, pr.right), top: Math.max(raw.top, pr.top), bottom: Math.min(raw.bottom, pr.bottom) };
      if (r.right - r.left < 1 || r.bottom - r.top < 1) continue;
      for (const { el, r: cr } of hit) {
        if (el.contains(node) || el.contains(parent)) continue;
        if (meets(r, cr)) problems.push(`text "${node.nodeValue.trim().slice(0, 30)}" overlaps ${describe(el)}`);
      }
    }
  }
  const wide = [...shell.querySelectorAll("*")].filter((el) => {
    const s = getComputedStyle(el);
    return (s.overflowX === "auto" || s.overflowX === "scroll") && el.scrollWidth > el.clientWidth + 1;
  });
  for (const el of wide) problems.push(`${el.tagName.toLowerCase()} scrolls sideways`);
  if (shell.scrollHeight > shell.clientHeight + 1) problems.push(`content is taller than the shape (${shell.scrollHeight} > ${shell.clientHeight})`);
  return problems;
};

async function step(page, s) {
  const [kind, ...rest] = s.split(":");
  const arg = rest.join(":");
  switch (kind) {
    case "wait":
      await page.waitForTimeout(Number(arg));
      return;
    case "nav":
      await page.locator("nav button", { hasText: new RegExp(`^${arg}`) }).first().click();
      break;
    case "tile":
      await page.locator("button[aria-pressed]", { hasText: arg }).first().click();
      break;
    case "btn":
      await page.locator(".shell button", { hasText: new RegExp(`^${arg}$`) }).first().click();
      break;
    case "card":
      await page.locator('[data-ui="card"]', { hasText: arg }).first().click();
      break;
    case "summary":
      await page.locator("summary", { hasText: new RegExp(`^${arg}$`) }).first().click();
      break;
    case "chip":
      await page.locator('[data-ui="filter-chip"]', { hasText: new RegExp(`^${arg}$`) }).click();
      break;
    case "pick":
      await page.locator('[data-ui="card-pick"]').nth(Number(arg)).click();
      break;
    case "shiftpick":
      await page.locator('[data-ui="card-pick"]').nth(Number(arg)).click({ modifiers: ["Shift"] });
      break;
    default:
      throw new Error(`unknown step ${s}`);
  }
  await page.waitForTimeout(250);
}

async function load(page, base, id, steps) {
  await page.goto(`${base}/island-preview.html?view=p4&state=${id}`);
  await page.waitForSelector(".shell .in > *");
  await page.addStyleTag({ content: "*, *::before, *::after { transition: none !important; animation-duration: 0s !important; }" });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(600);
  for (const s of steps ?? []) await step(page, s);
}

const active = (page) =>
  page.evaluate(() => {
    const el = document.activeElement;
    return { tag: el?.tagName ?? "", text: (el?.textContent ?? "").trim(), label: el?.getAttribute("aria-label") ?? "", value: el instanceof HTMLInputElement ? el.value : "", inDialog: !!el?.closest('[role="alertdialog"]') };
  });

const ringSnapshot = (el) => {
  const box = el.closest("label, [data-ui]") ?? el.parentElement ?? el;
  const nodes = [el, box, ...box.querySelectorAll("*")];
  return nodes.map((n) => {
    const s = getComputedStyle(n);
    return `${s.boxShadow}|${s.outlineStyle}${s.outlineWidth}`;
  }).join(";");
};

async function hasRing(page) {
  return page.evaluate(
    ({ snap }) => {
      const el = document.activeElement;
      if (!el || el === document.body) return "nothing has focus";
      const snapshot = new Function("el", `return (${snap})(el)`);
      const after = snapshot(el);
      el.blur();
      const before = snapshot(el);
      el.focus();
      return after !== before ? "" : `${el.tagName.toLowerCase()} "${(el.getAttribute("aria-label") ?? el.textContent ?? "").trim().slice(0, 24)}" shows no focus ring`;
    },
    { snap: ringSnapshot.toString() },
  );
}

async function tabRings(page, failures, label) {
  await page.evaluate(() => document.activeElement?.blur?.());
  const seen = new Set();
  for (let i = 0; i < 70; i++) {
    await page.keyboard.press("Tab");
    const inside = await page.evaluate(() => {
      const el = document.activeElement;
      return !!el && el !== document.body && !!el.closest(".shell");
    });
    if (!inside) break;
    const key = await page.evaluate(() => {
      const el = document.activeElement;
      return `${el.tagName}|${el.getAttribute("aria-label") ?? ""}|${(el.textContent ?? "").trim().slice(0, 30)}|${el instanceof HTMLInputElement ? el.id + el.name + el.value : ""}`;
    });
    if (seen.has(key)) continue;
    seen.add(key);
    const ring = await hasRing(page);
    if (ring) failures.push(`${label}: ${ring}`);
  }
}

function expectFacts(expect, f, failures, label) {
  const bad = (m) => failures.push(`${label}: ${m}`);
  const need = [...(expect.text ?? []), ...(expect.dynamic ? expect.dynamic() : [])];
  for (const t of need) if (!f.text.includes(t)) bad(`missing text "${t}"`);
  for (const t of expect.absent ?? []) if (f.text.includes(t)) bad(`should not show "${t}"`);
  for (const n of expect.names ?? []) if (!f.names.some((x) => x.includes(n))) bad(`missing accessible name "${n}"`);
  for (const n of expect.landmarks ?? []) if (!f.landmarks.includes(n)) bad(`missing landmark named "${n}" (have ${JSON.stringify(f.landmarks)})`);
  if (expect.role && !f.roles.includes(expect.role)) bad(`missing role ${expect.role}`);
  for (const [text, variant] of Object.entries(expect.variants ?? {})) {
    const b = f.buttons.find((x) => x.text === text) ?? f.buttons.find((x) => x.text.includes(text));
    if (!b || b.variant !== variant) bad(`button "${text}" is ${b?.variant ?? "missing"}, expected ${variant}`);
  }
  if (expect.order) {
    const at = expect.order.map((t) => f.text.indexOf(t));
    if (at.some((i) => i < 0) || at.some((v, i) => i > 0 && v < at[i - 1])) bad(`"${expect.order.join('" does not come before "')}"`);
  }
  if (expect.placeholder && f.placeholder !== expect.placeholder) bad(`the search field says "${f.placeholder}", expected "${expect.placeholder}"`);
  if (expect.noAside && f.asides !== 0) bad("the details column is shown with nothing to show in it");
  if (expect.chip && !f.chips.includes(expect.chip)) bad(`missing the "${expect.chip}" chip (have ${JSON.stringify(f.chips)})`);
  for (const n of expect.switches ?? []) if (!f.switches.some((s) => s.name.startsWith(n))) bad(`missing Switch "${n}"`);
  for (const [n, radios] of Object.entries(expect.groups ?? {})) {
    const g = f.groups.find((x) => x.name === n);
    if (!g || g.radios !== radios) bad(`Segmented "${n}" has ${g?.radios ?? "no"} options, expected ${radios}`);
  }
  for (const n of expect.checkboxes ?? []) if (!f.checkboxes.includes(n)) bad(`missing check "${n}"`);
  if (f.text.includes("undefined") || f.text.includes("NaN")) bad("the text contains undefined or NaN");
}

const calls = (page) => page.evaluate(() => window.__calls);

async function runCheck(name, page, base, id, expect, failures, label) {
  const bad = (m) => failures.push(`${label}: ${name}: ${m}`);
  switch (name) {
    case "chips": {
      const want = { Text: 2, Links: 1, "Photos and videos": 2, Files: 2, All: 7 };
      for (const [chip, n] of Object.entries(want)) {
        await page.locator('[data-ui="filter-chip"]', { hasText: new RegExp(`^${chip}$`) }).click();
        await page.waitForTimeout(500);
        const got = await page.locator('[data-ui="card"]').count();
        if (got !== n) bad(`the ${chip} chip shows ${got} cards, expected ${n}`);
      }
      const gets = await page.evaluate(() => window.__gets);
      for (const k of ["text", "links", "media", "files"]) if (!gets.some((u) => u.includes(`filter=${k}`))) bad(`no request asked the server for filter=${k}`);
      await page.locator('[data-ui="filter-chip"]', { hasText: /^Links$/ }).click();
      await page.keyboard.press("ArrowRight");
      await page.waitForTimeout(300);
      if ((await page.locator('[data-ui="filter-chip"][aria-checked="true"]').textContent()) !== "Photos and videos") bad("ArrowRight on the chips did not move to the next kind");
      break;
    }
    case "shelf": {
      await load(page, base, id, []);
      const group = page.locator("section[aria-label='On the shelf'] [data-ui=card]");
      if ((await group.count()) !== 1) bad("the shelf card is not alone in its On the shelf group");
      break;
    }
    case "empty-actions": {
      await page.locator("button", { hasText: "Open Phones" }).click();
      await page.waitForTimeout(250);
      if (!(await page.locator("h2", { hasText: "Phones" }).count())) bad("Open Phones did not open the Phones page");
      await load(page, base, id, []);
      await page.locator("button", { hasText: "Add your phone" }).click();
      await page.waitForTimeout(250);
      if (!(await page.locator("nav button[aria-current='true']", { hasText: "Add a phone" }).count())) bad("Add your phone did not open the Add a phone page");
      break;
    }
    case "pick-phone": {
      await page.locator("button[aria-pressed]", { hasText: "iPhone" }).click();
      await page.waitForTimeout(250);
      if (!(await page.locator("aside[aria-label='iPhone']").count())) bad("choosing the iPhone tile did not show iPhone in the details");
      const t = await page.locator("aside").innerText();
      if (!t.includes("Not secured") || !t.includes("9 Dec 2026")) bad("the iPhone details do not show Not secured and its short date");
      break;
    }
    case "rename": {
      const a = await active(page);
      if (a.tag !== "INPUT" || a.value !== "iPhone") bad(`Rename did not focus the name field (focus is on ${a.tag} "${a.value}")`);
      await page.locator("aside input").fill("");
      await page.locator("aside button", { hasText: "Save" }).click();
      await page.waitForTimeout(200);
      if (!(await page.locator("aside").innerText()).includes("Type a name first, up to 64 characters. Or choose Cancel to keep the old one.")) bad("an empty name does not say why");
      await page.keyboard.press("Escape");
      await page.waitForTimeout(200);
      const back = await active(page);
      if (back.label !== "Rename iPhone") bad(`Escape did not return focus to Rename (focus is on "${back.label || back.text}")`);
      await page.locator("button", { hasText: "Rename" }).click();
      await page.locator("aside input").fill("Priya's iPhone");
      await page.locator("aside button", { hasText: "Save" }).click();
      await page.waitForTimeout(300);
      const c = (await calls(page)).find((x) => x.url.endsWith("/rename"));
      if (!c || c.body.name !== "Priya's iPhone") bad(`Save sent ${JSON.stringify(c)}`);
      break;
    }
    case "remove-escape": {
      await page.keyboard.press("Escape");
      await page.waitForTimeout(200);
      if ((await page.locator('[role="alertdialog"]').count()) !== 0) bad("Escape did not cancel the remove confirm");
      const a = await active(page);
      if (a.text !== "Remove this phone") bad(`focus did not return to Remove this phone (focus is on "${a.text}")`);
      await page.locator("button", { hasText: "Remove this phone" }).click();
      const remove = page.locator('[role="alertdialog"] button', { hasText: /^Remove$/ });
      await remove.dblclick();
      await page.waitForTimeout(300);
      const n = (await calls(page)).filter((x) => x.url.endsWith("/revoke")).length;
      if (n !== 1) bad(`a double click on Remove sent ${n} requests, expected 1`);
      break;
    }
    case "open-settings": {
      await page.locator("button", { hasText: "Open Settings" }).click();
      await page.waitForTimeout(250);
      if (!(await page.locator("h2", { hasText: "Settings" }).count())) bad("Open Settings did not open the Settings page");
      break;
    }
    case "secure-phone": {
      const secure = page.locator("button", { hasText: "Secure this phone" });
      await secure.click();
      await page.waitForTimeout(300);
      if (!(await page.locator('[role="alert"]', { hasText: "Open sharebhai on the phone, on this Wi-Fi." }).count())) bad("an away phone gives no reason Secure this phone did nothing");
      await page.evaluate(() => {
        window.__secureOk = true;
      });
      await secure.click();
      await page.waitForTimeout(300);
      if (!(await page.locator('[role="status"]', { hasText: "Check iPhone. It shows the steps." }).count())) bad("Secure this phone does not say where to look next");
      if (!(await calls(page)).some((c) => c.url === "/pc/api/devices/d2/secure")) bad("Secure this phone did not ask the PC");
      if ((await page.locator("details", { hasText: "Make a new certificate" }).getAttribute("open")) !== null) bad("Make a new certificate is not tucked into a closed Advanced area");
      await load(page, base, id, ["nav:Security", "wait:300"]);
      await page.locator("button", { hasText: "Copy address" }).click();
      await page.waitForTimeout(200);
      break;
    }
    case "full-fingerprint": {
      const link = page.locator('[data-ui="link-button"][aria-expanded]');
      await link.click();
      if (!(await page.locator("text=7F:3A:91:C2").count())) bad("Show the full fingerprint did not show it");
      if ((await link.getAttribute("aria-expanded")) !== "true") bad("the full fingerprint toggle does not say it is expanded");
      break;
    }
    case "certificate-escape": {
      await page.keyboard.press("Escape");
      await page.waitForTimeout(200);
      if ((await page.locator('[role="alertdialog"]').count()) !== 0) bad("Escape did not cancel Make a new certificate");
      const a = await active(page);
      if (a.text !== "Make a new certificate") bad(`focus did not return to Make a new certificate (focus is on "${a.text}")`);
      await page.locator("button", { hasText: "Make a new certificate" }).click();
      await page.locator('[role="alertdialog"] button', { hasText: /^Make new$/ }).dblclick();
      await page.waitForTimeout(400);
      const n = (await calls(page)).filter((x) => x.url.endsWith("/secure/regenerate")).length;
      if (n !== 1) bad(`a double click on Make new sent ${n} requests, expected 1`);
      break;
    }
    case "saves": {
      const post = async (act, match) => {
        const before = (await calls(page)).length;
        await act();
        await page.waitForTimeout(250);
        const got = (await calls(page)).slice(before).filter((c) => c.url === "/pc/api/settings");
        if (got.length !== 1 || JSON.stringify(got[0].body) !== JSON.stringify(match)) bad(`expected one save of ${JSON.stringify(match)}, got ${JSON.stringify(got.map((g) => g.body))}`);
      };
      const row = (n) => page.locator("label", { hasText: n });
      await post(() => row("Show Bhai").first().click(), { showBhai: false });
      if ((await page.locator('[data-ui="bhai"]').count()) !== 0) bad("Show Bhai off left Bhai on screen");
      await post(() => row("Show Bhai").first().click(), { showBhai: true });
      await post(() => page.locator("label", { hasText: /^Still$/ }).click(), { bhaiEnergy: "still" });
      await post(() => page.locator("label", { hasText: /^Lively$/ }).click(), { bhaiEnergy: "lively" });
      await post(() => page.locator("label", { hasText: /^Today$/ }).click(), { rotatingLine: { today: true } });
      await post(() => page.locator("label", { hasText: /^Tips$/ }).click(), { rotatingLine: { tips: false } });
      await post(() => page.locator("label", { hasText: /^1 GB$/ }).click(), { maxFileBytes: 1024 ** 3 });
      await post(() => page.locator("label", { hasText: /^90 days$/ }).click(), { retentionDays: 90 });
      await page.locator("label", { hasText: /^Calm$/ }).locator("input").focus();
      await post(() => page.keyboard.press("ArrowRight"), { bhaiEnergy: "still" });
      await page.locator('input[role="switch"]').nth(1).focus();
      await post(() => page.keyboard.press("Space"), { pcClipboardPush: false });
      const off = await page.locator('input[role="switch"]').nth(1).isChecked();
      if (off) bad("the Switch did not turn off after Space");
      break;
    }
    case "clear-escape": {
      await page.keyboard.press("Escape");
      await page.waitForTimeout(200);
      if ((await page.locator('[role="alertdialog"]').count()) !== 0) bad("Escape did not cancel the clear confirm");
      const a = await active(page);
      if (a.text !== "Clear unpinned items") bad(`focus did not return to Clear unpinned items (focus is on "${a.text}")`);
      break;
    }
    case "clear-once": {
      await page.locator('[role="alertdialog"] button', { hasText: /^Delete 45$/ }).dblclick();
      await page.waitForTimeout(300);
      const n = (await calls(page)).filter((x) => x.url.endsWith("/clear-unpinned")).length;
      if (n !== 1) bad(`a double click on Delete 45 sent ${n} requests, expected 1`);
      break;
    }
    case "error-under-row": {
      await page.locator("nav button", { hasText: /^Settings/ }).click();
      const row = page.locator("label", { hasText: "Start with Windows" }).locator("xpath=ancestor::div[contains(@class,'row')][1]");
      const t = await row.innerText();
      if (!t.includes(SETTING_ERROR)) bad("the save error is not under the Start with Windows row");
      const alert = row.locator('[role="alert"]');
      const box = await alert.boundingBox();
      const sw = await row.locator("label").first().boundingBox();
      if (!box || !sw || box.y < sw.y) bad("the save error is not below the row's label");
      break;
    }
    case "turn-on-public": {
      await page.evaluate(() => {
        window.__lanPublic = true;
      });
      await page.locator("button", { hasText: /^Turn on$/ }).click();
      await page.waitForTimeout(300);
      const text = await page.locator('[data-ui="banner"]').innerText();
      if (!text.includes("This Wi-Fi is set to Public.")) bad("a Public network answer does not name Public as the reason");
      const make = page.locator("button", { hasText: "Make this network Private" });
      if ((await make.getAttribute("data-variant")) !== "primary") bad("Make this network Private is not the primary on a Public network");
      if (await page.locator("button", { hasText: /^Turn on$/ }).count()) bad("Turn on still competes with Make this network Private on a Public network");
      if (await page.locator("button", { hasText: "Open network settings" }).count()) bad("the inexact network settings link is back");
      if (!(await page.locator('[data-ui="link-button"]', { hasText: "Share here anyway" }).count())) bad("a Public network answer offers no explicit Share here anyway choice");
      const lan = (await calls(page)).filter((c) => c.url === "/pc/api/lan/open");
      if (lan.length !== 1) bad(`Turn on called the address ${lan.length} times, expected 1`);
      if (lan.some((c) => c.body !== undefined)) bad(`Turn on sent ${JSON.stringify(lan[0].body)}, it must send nothing (never allowPublic)`);
      await page.locator("button", { hasText: "Make this network Private" }).click();
      await page.waitForTimeout(250);
      if (!(await calls(page)).some((c) => c.url === "/pc/api/network/make-private")) bad("Make this network Private did not call the PC");
      const declined = await page.locator('[data-ui="banner"] [role="status"]', { hasText: "Windows did not change the network." }).count();
      if (declined !== 1) bad("a declined admin prompt shows no hand route in the banner");
      if (!(await page.locator('[data-ui="banner"] li', { hasText: "Choose Private network." }).count())) bad("a declined admin prompt shows no Settings steps");
      break;
    }
    case "public-chosen": {
      const row = page.locator("div", { hasText: "Wi-Fi sharing" }).filter({ has: page.locator('[data-ui="chip"]') }).last();
      const stop = page.locator('[data-ui="link-button"]', { hasText: "Stop sharing on Public networks" });
      if ((await stop.count()) !== 1) bad("the Public choice line has no Stop sharing link");
      const lineBox = await stop.boundingBox();
      const labelBox = await page.locator("b", { hasText: /^Wi-Fi sharing$/ }).boundingBox();
      if (!lineBox || !labelBox || lineBox.y < labelBox.y) bad("the Public choice line is not under the Wi-Fi sharing label");
      if (!(await row.count())) bad("the Wi-Fi sharing row is missing");
      await page.evaluate(() => {
        window.__failForget = true;
      });
      await stop.click();
      await page.waitForTimeout(250);
      const failed = await page.locator('[role="alert"]', { hasText: "Could not save the change, so nothing changed. Try again." }).count();
      if (failed !== 1) bad("a failed Stop sharing shows no plain error under the Wi-Fi sharing row");
      await page.evaluate(() => {
        window.__failForget = false;
      });
      await stop.click();
      await page.waitForTimeout(250);
      const forget = (await calls(page)).filter((c) => c.url === "/pc/api/lan/forget-public");
      if (forget.length !== 2) bad(`Stop sharing on Public networks called the PC ${forget.length} times, expected 2 (one failed, one retried)`);
      if (await page.locator('[role="alert"]', { hasText: "Could not save the change" }).count()) bad("the error stayed after a successful retry")
      break;
    }
    case "public-banner": {
      await page.evaluate(() => {
        window.__network = "public";
      });
      await page.locator("nav button", { hasText: /^Security/ }).click();
      await page.locator("nav button", { hasText: /^Settings/ }).click();
      await page.waitForTimeout(300);
      const text = await page.locator('[data-ui="banner"]').innerText();
      if (!text.includes("This Wi-Fi is set to Public.")) bad("a Public network is not named as the reason sharing is off");
      if (text.includes("Windows may ask once")) bad("the Private copy shows on a Public network");
      if (await page.locator("button", { hasText: /^Turn on$/ }).count()) bad("the Public banner still leads with Turn on");
      const anyway = page.locator('[data-ui="link-button"]', { hasText: "Share here anyway" });
      if ((await anyway.count()) !== 1) bad("the Public banner has no Share anyway link");
      await page.evaluate(() => {
        window.__lanPublic = true;
      });
      await anyway.click();
      await page.waitForTimeout(300);
      const sent = (await calls(page)).filter((c) => c.url === "/pc/api/lan/open").map((c) => JSON.stringify(c.body));
      if (sent.length !== 1 || sent[0] !== '{"allowPublic":true}') bad(`Share anyway sent ${sent.join(",")}, expected one allowPublic true`);
      await page.evaluate(() => {
        window.__network = "private";
        window.__publicAllowed = false;
      });
      await page.locator("nav button", { hasText: /^Security/ }).click();
      await page.locator("nav button", { hasText: /^Settings/ }).click();
      await page.waitForTimeout(300);
      if ((await page.locator('[data-ui="banner"]').innerText()).includes("set to Public")) bad("a Private network still shows the Public banner");
      break;
    }
    case "addphone-no-aside": {
      await page.locator("nav button", { hasText: "Add a phone" }).click();
      await page.waitForTimeout(250);
      if (await page.locator("aside").count()) bad("Add a phone keeps an empty aside column beside the steps");
      break;
    }
    case "settings-dot": {
      const dot = page.locator('nav button', { hasText: /^Settings/ }).locator('[data-ui="presence-dot"][data-state="busy"]');
      if ((await dot.count()) !== 1) bad("Settings has no attention dot while phones can't reach this PC");
      else if ((await dot.getAttribute("aria-label")) !== "Phones can't reach this PC") bad("the Settings dot has no name");
      break;
    }
    case "public-fix": {
      await page.locator("button", { hasText: "Make this network Private" }).first().click();
      await page.waitForTimeout(250);
      if (!(await calls(page)).some((c) => c.url === "/pc/api/network/make-private")) bad("Make this network Private did not call the PC");
      if (!(await page.locator('[data-ui="banner"] li', { hasText: "Choose Private network." }).count())) bad("a declined admin prompt shows no Settings steps");
      await page.locator('[data-ui="link-button"]', { hasText: "Share anyway" }).first().click();
      await page.waitForTimeout(250);
      const sent = (await calls(page)).filter((c) => c.url === "/pc/api/lan/open").map((c) => JSON.stringify(c.body));
      if (!sent.includes('{"allowPublic":true}')) bad(`Share anyway sent ${sent.join(",")}, expected allowPublic true`);
      break;
    }
    case "bulk-keyboard": {
      await load(page, base, id, []);
      const card = (n) => page.locator('[data-ui="card"]').nth(n);
      await card(0).focus();
      await page.keyboard.press("Shift+ArrowRight");
      await page.waitForTimeout(250);
      let f = await page.evaluate(facts);
      if (f.selected !== 2) bad(`Shift+Arrow selected ${f.selected} cards, expected 2`);
      const focused = await page.evaluate(() => document.activeElement?.closest("[data-card-id]")?.getAttribute("data-card-id"));
      const second = await card(1).evaluate((el) => el.closest("[data-card-id]").getAttribute("data-card-id"));
      if (focused !== second) bad("Shift+Arrow did not move focus to the next card");
      await page.keyboard.press("Shift+ArrowRight");
      await page.waitForTimeout(250);
      f = await page.evaluate(facts);
      if (f.selected !== 3) bad(`a second Shift+Arrow selected ${f.selected} cards, expected 3`);
      await page.keyboard.press("Shift+ArrowLeft");
      await page.waitForTimeout(250);
      f = await page.evaluate(facts);
      if (f.selected !== 2) bad(`Shift+ArrowLeft left ${f.selected} selected, expected 2`);
      await load(page, base, id, []);
      await card(0).focus();
      await page.keyboard.press("Space");
      await card(2).focus();
      await page.keyboard.press("Shift+Space");
      await page.waitForTimeout(250);
      f = await page.evaluate(facts);
      if (f.selected !== 3) bad(`Shift+Space selected ${f.selected} cards, expected 3`);
      if (!f.text.includes("3 selected")) bad("the toolbar does not say 3 selected after Shift+Space");
      break;
    }
    case "bulk-filter": {
      await load(page, base, id, ["pick:0", "shiftpick:2"]);
      await page.locator('[data-ui="filter-chip"]', { hasText: /^Text$/ }).click();
      await page.waitForTimeout(500);
      await page.locator('[data-ui="filter-chip"]', { hasText: /^All$/ }).click();
      await page.waitForTimeout(500);
      const f = await page.evaluate(facts);
      if (f.selected !== 0) bad(`${f.selected} cards are still selected after the filter changed and changed back`);
      if (f.searchField !== 1) bad("the search row did not come back after the filter changed");
      if (f.text.includes("3 selected")) bad("the details still say 3 selected after the selection cleared");
      break;
    }
    case "bulk-focus": {
      await load(page, base, id, ["pick:0", "shiftpick:2"]);
      await page.locator('[data-ui="bulk"] button', { hasText: /^Pin$/ }).click();
      await page.waitForTimeout(400);
      let a = await active(page);
      if (a.tag !== "H2" || a.text !== "Everything") bad(`focus after a bulk Pin is on ${a.tag} "${a.text}", expected the Everything heading`);
      await load(page, base, id, ["pick:0", "shiftpick:2", "btn:Delete"]);
      await page.locator('[role="alertdialog"] button', { hasText: /^Yes, delete 3$/ }).click();
      await page.waitForTimeout(700);
      a = await active(page);
      if (a.tag !== "H2" || a.text !== "Everything") bad(`focus after a bulk Delete is on ${a.tag} "${a.text}", expected the Everything heading`);
      break;
    }
    case "bulk-once": {
      await load(page, base, id, ["pick:0", "shiftpick:2", "btn:Delete"]);
      await page.locator('[role="alertdialog"] button', { hasText: /^Yes, delete 3$/ }).dblclick();
      await page.waitForTimeout(700);
      const n = (await calls(page)).filter((x) => x.url === "/pc/api/items/delete").length;
      if (n !== 1) bad(`a double click on Yes, delete 3 sent ${n} requests, expected 1`);
      await load(page, base, id, ["pick:0", "shiftpick:2"]);
      await page.locator('[data-ui="bulk"] button', { hasText: /^Pin$/ }).dblclick();
      await page.waitForTimeout(500);
      const p = (await calls(page)).filter((x) => x.url === "/pc/api/items/pin").length;
      if (p !== 1) bad(`a double click on Pin sent ${p} requests, expected 1`);
      break;
    }
    case "bulk-clear": {
      await load(page, base, id, ["pick:0", "shiftpick:2"]);
      await page.locator('button[aria-label="Clear selection"]').click();
      await page.waitForTimeout(250);
      const a = await active(page);
      if (a.tag !== "H2") bad(`focus after Clear selection is on ${a.tag}, expected the heading`);
      const f = await page.evaluate(facts);
      if (f.selected !== 0 || f.searchField !== 1) bad("Clear selection did not bring the search row back");
      break;
    }
    case "received-no-chips": {
      await page.locator("nav button", { hasText: /^Received/ }).click();
      await page.waitForTimeout(300);
      if ((await page.locator('[data-ui="filter-chip"]').count()) !== 0) bad("Received shows kind chips that do not filter it");
      await page.locator("nav button", { hasText: /^Moving now/ }).click();
      await page.waitForTimeout(300);
      if ((await page.locator('[data-ui="filter-chip"]').count()) === 0) bad("Moving now lost its kind chips");
      break;
    }
    case "pick-label": {
      const pick = page.locator('[data-ui="card-pick"]').first();
      const before = await pick.getAttribute("aria-label");
      await pick.click();
      await page.waitForTimeout(200);
      const after = await page.locator('[data-ui="card-pick"]').first().getAttribute("aria-label");
      if (before !== after || !/^Select .+/.test(before ?? "")) bad(`the pick button label changed from "${before}" to "${after}"`);
      if ((await page.locator('[data-ui="card-pick"]').first().getAttribute("aria-pressed")) !== "true") bad("the pick button does not say it is pressed");
      break;
    }
    case "show-older": {
      await page.evaluate(() => {
        window.__older = true;
      });
      await page.locator("input[aria-label='Search']").fill("e");
      await page.waitForTimeout(700);
      const button = page.locator("button", { hasText: "Show older" });
      await button.dblclick();
      await page.waitForTimeout(700);
      const asks = (await page.evaluate(() => window.__gets)).filter((u) => u.includes("before=99")).length;
      if (asks !== 1) bad(`a double click on Show older asked for the older page ${asks} times, expected 1`);
      const ids = await page.locator("[data-card-id]").evaluateAll((els) => els.map((e) => e.getAttribute("data-card-id")));
      if (new Set(ids).size !== ids.length) bad("Show older listed an item twice");
      break;
    }
    case "failed-search": {
      await page.evaluate(() => {
        window.__failItems = true;
      });
      await page.locator("input[aria-label='Search']").fill("gate");
      await page.waitForTimeout(700);
      const t = await page.locator(".shell").innerText();
      if (t.includes("Searching")) bad("a failed search still says Searching");
      if (!t.includes("Could not load the list from this PC. Choose Try again.")) bad("a failed search does not say what to do");
      await page.evaluate(() => {
        window.__failItems = false;
      });
      await page.locator("button", { hasText: "Try again" }).click();
      await page.waitForTimeout(600);
      const after = await page.locator(".shell").innerText();
      if (after.includes("Could not load the list") || !after.includes("Meet at the east gate")) bad("Try again did not bring the results back");
      break;
    }
    case "empty-no-counts": {
      const counts = await page.locator("nav em").count();
      if (counts !== 0) bad(`the empty state still shows ${counts} counts in the navigation`);
      break;
    }
    case "secure-failed": {
      await load(page, base, id, []);
      await page.evaluate(() => {
        window.__failSecure = true;
      });
      await step(page, "nav:Security");
      await page.waitForTimeout(400);
      await page.evaluate(() => {
        window.__failSecure = false;
      });
      const t = await page.locator(".shell").innerText();
      if (t.includes("Reading the certificate")) bad("a failed read still says Reading the certificate");
      if (!(await page.locator("aside button", { hasText: "Try again" }).count())) bad("the details column has no Try again");
      await page.locator("aside button", { hasText: "Try again" }).click();
      await page.waitForTimeout(400);
      if (!(await page.locator("aside").innerText()).includes("Copy address")) bad("Try again did not bring the certificate back");
      break;
    }
    case "plain-confirm": {
      const nested = await page.evaluate(() => {
        const dialog = document.querySelector('[role="alertdialog"]');
        const parent = dialog?.parentElement;
        if (!parent || parent === document.querySelector(".shell")) return "";
        const s = getComputedStyle(parent);
        const own = s.boxShadow !== "none" || s.backgroundImage !== "none" || parseFloat(s.paddingLeft) > 0 || parseFloat(s.borderTopWidth) > 0;
        return own ? "the confirm sits in a second box" : "";
      });
      if (nested) bad(nested);
      break;
    }
    case "last-write-wins": {
      await page.evaluate(() => {
        window.__settingsDelay = 300;
      });
      const before = (await calls(page)).length;
      await page.locator("label", { hasText: /^Still$/ }).click();
      await page.locator("label", { hasText: /^Lively$/ }).click();
      await page.locator("label", { hasText: /^Calm$/ }).click();
      await page.waitForTimeout(1000);
      const energy = (await calls(page)).slice(before).filter((c) => c.url === "/pc/api/settings").map((c) => c.body.bhaiEnergy);
      if (JSON.stringify(energy) !== JSON.stringify(["still", "calm"])) bad(`three quick energy choices sent ${JSON.stringify(energy)}, expected ["still","calm"]`);
      if (!(await page.locator("label", { hasText: /^Calm$/ }).locator("input").isChecked())) bad("the last choice (Calm) is not the one shown");
      const mark = (await calls(page)).length;
      await page.locator("label", { hasText: /^Tips$/ }).click();
      await page.locator("label", { hasText: /^Today$/ }).click();
      await page.waitForTimeout(1000);
      const lines = (await calls(page)).slice(mark).filter((c) => c.url === "/pc/api/settings").map((c) => c.body.rotatingLine);
      const merged = Object.assign({}, ...lines);
      if (merged.tips !== false || merged.today !== true) bad(`two quick line choices lost one: ${JSON.stringify(lines)}`);
      break;
    }
    case "moving-search": {
      await page.locator("input[aria-label='Search']").fill("report");
      await page.waitForTimeout(500);
      const gets = (await page.evaluate(() => window.__gets)).filter((u) => u.includes("q=report"));
      if (gets.length) bad(`searching Moving now asked the server (${gets[0]})`);
      const n = await page.locator('[data-ui="card"]').count();
      if (n !== 1) bad(`searching report in Moving now shows ${n} cards, expected 1`);
      await page.locator("input[aria-label='Search']").fill("");
      await page.locator('[data-ui="filter-chip"]', { hasText: /^Files$/ }).click();
      await page.waitForTimeout(400);
      const m = await page.locator('[data-ui="card"]').count();
      if (m !== 1) bad(`the Files chip in Moving now shows ${m} cards, expected 1`);
      await page.locator('[data-ui="filter-chip"]', { hasText: /^Text$/ }).click();
      await page.waitForTimeout(400);
      const t = await page.locator('[data-ui="card"]').count();
      if (t !== 0) bad(`the Text chip in Moving now shows ${t} cards, expected 0`);
      break;
    }
    case "bulk-wide-confirm": {
      await load(page, base, id, ["pick:0", "shiftpick:2", "btn:Delete"]);
      const widths = await page.evaluate(() => {
        const d = document.querySelector('[role="alertdialog"]').getBoundingClientRect();
        const bar = document.querySelector('[data-ui="bulk"]').getBoundingClientRect();
        return { d: d.width, bar: bar.width };
      });
      if (widths.d < widths.bar - 2) bad(`the delete confirm is ${Math.round(widths.d)} px wide, the bar is ${Math.round(widths.bar)} px`);
      break;
    }
    default:
      throw new Error(`unknown check ${name}`);
  }
}

const TALL = 1500;

async function snap(page, base, outDir, id, size) {
  const expect = EXPECT[id];
  await load(page, base, id, expect.steps);
  await page.evaluate(() => document.activeElement?.blur?.());
  if (expect.focus) await load(page, base, id, expect.steps);
  const height = expect.tall ? TALL : size[1];
  if (expect.tall) {
    await page.setViewportSize({ width: size[0], height });
    await page.evaluate((h) => {
      const shell = document.querySelector(".shell");
      shell.style.height = `${h - 120}px`;
      shell.style.maxHeight = "none";
      for (let el = shell.querySelector(".in"); el && el.children.length; el = el.firstElementChild) {
        el.style.height = "100%";
        el.style.maxHeight = "none";
        if (el.matches('[data-aside], [class*="panel"]')) break;
      }
    }, height);
  }
  await page.waitForTimeout(300);
  if (!expect.focus) await page.mouse.move(0, 0);
  const box = await page.locator(SHELL).boundingBox();
  const pad = 28;
  const x = Math.max(0, box.x - pad);
  const y = Math.max(0, box.y - pad);
  await page.screenshot({ path: path.join(outDir, `p4-${id}.png`), clip: { x, y, width: Math.min(size[0] - x, box.width + pad * 2), height: Math.min(height - y, box.height + pad * 2) } });
  if (expect.tall) await page.setViewportSize({ width: size[0], height: size[1] });
}

export async function checkIslandP4(browser, base, webRoot, failures, size) {
  const ids = p4StateIds(webRoot);
  for (const id of P4_IDS) if (!ids.includes(id)) failures.push(`island p4 ${id}: no such state in src/island/p4States.tsx`);
  for (const id of ids) if (!P4_IDS.includes(id)) failures.push(`island p4 ${id}: state has no expectations in scripts/island-p4-check.mjs`);
  const outDir = process.env.ISLAND_P4_PNG_DIR;
  if (outDir) mkdirSync(outDir, { recursive: true });
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, colorScheme: "dark" });
  const thumb = readFileSync(path.join(webRoot, "public/ui/media/beach-480.webp"));
  await context.route("**/pc/api/files/*/thumb", (route) => route.fulfill({ contentType: "image/webp", body: thumb }));
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  let frames = 0;
  for (const id of ids) {
    const expect = EXPECT[id];
    if (!expect) continue;
    const label = `island p4 ${id}, ${size[0]}px`;
    try {
      await load(page, base, id, expect.steps);
    } catch (error) {
      failures.push(`${label}: could not follow the steps (${String(error.message).split("\n")[0]})`);
      continue;
    }
    await page.waitForTimeout(300);
    frames++;
    expectFacts(expect, await page.evaluate(facts), failures, label);
    for (const p of await page.evaluate(panelProbe, { min: MIN_TARGET })) failures.push(`${label}: ${p}`);
    if (expect.scrollProbe) {
      await page.evaluate(() => {
        for (const el of document.querySelectorAll(".shell *")) if (el.scrollHeight > el.clientHeight + 4 && getComputedStyle(el).overflowY === "auto") el.scrollTop = el.scrollHeight;
      });
      await page.waitForTimeout(200);
      for (const p of await page.evaluate(panelProbe, { min: MIN_TARGET })) failures.push(`${label}, scrolled to the end: ${p}`);
      await page.evaluate(() => {
        for (const el of document.querySelectorAll(".shell *")) el.scrollTop = 0;
      });
    }
    if (expect.focus) {
      const a = await active(page);
      if (!a.inDialog || !expect.focus.test(a.text)) failures.push(`${label}: the confirm focuses "${a.text}", it must focus the safe choice`);
      if (expect.ring) {
        const ring = await page.evaluate(() => {
          const el = document.activeElement;
          return !!el && /0px 0px 0px 4px/.test(getComputedStyle(el).boxShadow);
        });
        if (!ring) failures.push(`${label}: the safe choice has focus but no visible ring`);
      }
    } else {
      await tabRings(page, failures, label);
    }
    if (outDir) await snap(page, base, outDir, id, size);
    for (const name of expect.checks ?? []) {
      try {
        await load(page, base, id, expect.steps);
        await runCheck(name, page, base, id, expect, failures, label);
      } catch (error) {
        failures.push(`${label}: ${name}: could not run (${String(error.message).split("\n")[0]})`);
      }
    }
  }
  for (const e of errors) failures.push(`island p4: page error ${e}`);
  await context.close();
  return frames;
}
