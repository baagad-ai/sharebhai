import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";
import { scan } from "./ui-rules-scan.mjs";

const script = path.join(path.dirname(fileURLToPath(import.meta.url)), "ui-rules.mjs");
const roots = [];

function project(files) {
  const root = mkdtempSync(path.join(os.tmpdir(), "ui-rules-"));
  roots.push(root);
  for (const [rel, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, rel)), { recursive: true });
    writeFileSync(path.join(root, rel), text);
  }
  return root;
}

function run(root) {
  const r = spawnSync(process.execPath, [script], { env: { ...process.env, UI_RULES_ROOT: root }, encoding: "utf8" });
  return { code: r.status, out: `${r.stdout}${r.stderr}` };
}

afterEach(() => {
  for (const r of roots.splice(0)) rmSync(r, { recursive: true, force: true });
});

describe("scan", () => {
  it("rejects the glass-era art in code, strings included, and names the line icons instead", () => {
    for (const [file, src] of [
      ["a.tsx", "const s = `/ui/glass/${kind}-s.webp`;"],
      ["a.ts", 'export const A = ["/ui/glass/phone.webp"];'],
      ["a.css", ".a{background-image:url(/ui/glass/file-l.webp)}"],
    ]) {
      const hits = scan(file, src);
      expect(hits.map((h) => h.rule), file).toEqual(["glass-art"]);
      expect(hits[0].message).toContain("<Icon name=");
    }
  });

  it("lets an @font-face rule name its family but still rejects a family anywhere else", () => {
    expect(scan("a.css", '@font-face{font-family:"Outfit";font-weight:400;src:url(a.woff2)}')).toEqual([]);
    const hits = scan("a.css", '@font-face{font-family:"Outfit"}.a{font-family:"Outfit"}');
    expect(hits.map((h) => h.rule)).toEqual(["font"]);
  });

  it("reports a raw colour of every kind", () => {
    const hits = scan("a.css", ".a{color:#fff;background:rgba(0,0,0,.4);border-color:hsl(10 20% 30%);fill:red}");
    expect(hits.map((h) => h.rule)).toEqual(["colour", "colour", "colour", "colour"]);
  });

  it("names the token for a font size, a radius and a spacing value", () => {
    const hits = scan("a.css", ".a{font-size:13px;border-radius:8px;padding:12px;gap:5px}");
    const text = hits.map((h) => h.message).join("\n");
    expect(text).toContain("use font: var(--sb-type-label) (13px)");
    expect(text).toContain("use var(--sb-r-sm) (10px)");
    expect(text).toContain("use var(--sb-space-3) (12px)");
    expect(text).toContain("use var(--sb-space-1-5) (6px)");
  });

  it("points a 15 px size at the touch button label token", () => {
    const text = scan("a.css", ".a{font-size:15px}").map((h) => h.message).join("\n");
    expect(text).toContain("use font: var(--sb-type-button-touch) (15px)");
  });

  it("allows a radius derived with calc() from tokens and rejects a calc() with a raw px", () => {
    expect(scan("a.css", ".a{border-radius:calc(var(--sb-r-xl) + var(--sb-space-1))}")).toEqual([]);
    expect(scan("a.css", ".a{border-radius:calc(var(--sb-r-xl) + 3px)}").map((h) => h.rule)).toEqual(["radius"]);
  });

  it("reports a raw font family", () => {
    const hits = scan("a.css", '.a{font-family:"Segoe UI",sans-serif}');
    expect(hits).toHaveLength(1);
    expect(hits[0].message).toContain("var(--sb-font)");
  });

  it("allows zero, 1px hairlines, percentages and sb tokens", () => {
    const css = `.a{padding:0 1px;margin:0;gap:var(--sb-space-2);border-radius:50%;border-radius:var(--sb-r-md);
      font:var(--sb-type-body);font-size:var(--sb-type-body);font-family:var(--sb-font);color:var(--sb-text);
      background:transparent;fill:currentColor;box-shadow:0 0 0 1px var(--sb-line);border:1px solid var(--sb-line)}`;
    expect(scan("a.css", css)).toEqual([]);
  });

  it("reads TSX style objects and attributes", () => {
    const tsx = `export const A = () => <svg fill="#fff"><g style={{ fontSize: 12, padding: "10px", borderRadius: 8, gap: 1 }} /></svg>;`;
    const rules = scan("a.tsx", tsx).map((h) => h.rule).sort();
    expect(rules).toEqual(["colour", "font", "radius", "spacing"]);
  });

  it("ignores HTML entities and page anchors", () => {
    expect(scan("a.tsx", 'export const A = () => <a href="#top">&#8212; ok</a>;')).toEqual([]);
  });

  it("reads raw colours in html", () => {
    expect(scan("a.html", '<body style="background:#2b3040">').map((h) => h.rule)).toEqual(["colour"]);
  });
});

describe("ui-rules gate", () => {
  it("fails while the glass-era art folder still ships", () => {
    const tokens = ":root { --sb-text: #ffffff; }\n";
    const root = project({
      "web/src/ui/tokens.css": tokens,
      "brand/src/tokens.css": tokens,
      "web/public/ui/glass/file-s.webp": "x",
    });
    const { code, out } = run(path.join(root, "web"));
    expect(code).toBe(1);
    expect(out).toContain("public/ui/glass");
  });

  it("fails on the first violation in a strict file under src/ui", () => {
    const root = project({ "src/ui/Bad/Bad.module.css": ".a { color: #ffffff; font-size: 13px; border-radius: 8px; padding: 12px; }\n" });
    const { code, out } = run(root);
    expect(code).toBe(1);
    expect(out).toContain("src/ui/Bad/Bad.module.css:1");
    expect(out).toContain("raw colour");
    expect(out).toContain("use font: var(--sb-type-label) (13px)");
    expect(out).toContain("use var(--sb-r-sm) (10px)");
    expect(out).toContain("use var(--sb-space-3) (12px)");
  });

  it("fails on a strict TSX file with a raw style value", () => {
    const root = project({ "src/ui/Bad/Bad.tsx": "export const Bad = () => <i style={{ fontSize: 12 }} />;\n" });
    expect(run(root).code).toBe(1);
  });

  it("passes a strict file that uses only tokens", () => {
    const root = project({
      "src/ui/Good/Good.module.css": ".a { color: var(--sb-text); padding: 0 var(--sb-space-3); font: var(--sb-type-body); border-radius: var(--sb-r-md); }\n",
    });
    expect(run(root).code).toBe(0);
  });

  it("leaves the token file alone when the brand copy matches it", () => {
    const tokens = ":root { --sb-text: #ffffff; --sb-space-3: 12px; }\n";
    const root = project({ "web/src/ui/tokens.css": tokens, "brand/src/tokens.css": tokens.replace(/\n/g, "\r\n") });
    expect(run(path.join(root, "web")).code).toBe(0);
  });

  it("fails when the app tokens and the brand tokens differ", () => {
    const root = project({
      "web/src/ui/tokens.css": ":root { --sb-text: #ffffff; }\n",
      "brand/src/tokens.css": ":root { --sb-text: #fefefe; }\n",
    });
    const { code, out } = run(path.join(root, "web"));
    expect(code).toBe(1);
    expect(out).toContain("src/ui/tokens.css and brand/src/tokens.css differ");
    expect(out).toContain("change both together");
  });

  it("fails when the brand tokens are missing", () => {
    const root = project({ "web/src/ui/tokens.css": ":root { --sb-text: #ffffff; }\n" });
    const { code, out } = run(path.join(root, "web"));
    expect(code).toBe(1);
    expect(out).toContain("brand/src/tokens.css");
  });

  it("holds every file under src to zero, not only src/ui", () => {
    const root = project({ "src/island/new.css": ".a { font-size: 14px; }\n" });
    const { code, out } = run(root);
    expect(code).toBe(1);
    expect(out).toContain("src/island/new.css:1");
    expect(out).not.toContain("baseline");
  });

  it("holds a root html page to zero", () => {
    const root = project({ "page.html": "<body style=\"background:#2b3040\">" });
    expect(run(root).code).toBe(1);
  });
});
