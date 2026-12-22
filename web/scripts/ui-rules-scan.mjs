const NAMED = [
  "aliceblue", "antiquewhite", "aqua", "aquamarine", "azure", "beige", "bisque", "black", "blanchedalmond", "blue",
  "blueviolet", "brown", "burlywood", "cadetblue", "chartreuse", "chocolate", "coral", "cornflowerblue", "cornsilk",
  "crimson", "cyan", "darkblue", "darkcyan", "darkgoldenrod", "darkgray", "darkgreen", "darkgrey", "darkkhaki",
  "darkmagenta", "darkolivegreen", "darkorange", "darkorchid", "darkred", "darksalmon", "darkseagreen", "darkslateblue",
  "darkslategray", "darkslategrey", "darkturquoise", "darkviolet", "deeppink", "deepskyblue", "dimgray", "dimgrey",
  "dodgerblue", "firebrick", "floralwhite", "forestgreen", "fuchsia", "gainsboro", "ghostwhite", "gold", "goldenrod",
  "gray", "green", "greenyellow", "grey", "honeydew", "hotpink", "indianred", "indigo", "ivory", "khaki", "lavender",
  "lavenderblush", "lawngreen", "lemonchiffon", "lightblue", "lightcoral", "lightcyan", "lightgoldenrodyellow",
  "lightgray", "lightgreen", "lightgrey", "lightpink", "lightsalmon", "lightseagreen", "lightskyblue", "lightslategray",
  "lightslategrey", "lightsteelblue", "lightyellow", "lime", "limegreen", "linen", "magenta", "maroon",
  "mediumaquamarine", "mediumblue", "mediumorchid", "mediumpurple", "mediumseagreen", "mediumslateblue",
  "mediumspringgreen", "mediumturquoise", "mediumvioletred", "midnightblue", "mintcream", "mistyrose", "moccasin",
  "navajowhite", "navy", "oldlace", "olive", "olivedrab", "orange", "orangered", "orchid", "palegoldenrod", "palegreen",
  "paleturquoise", "palevioletred", "papayawhip", "peachpuff", "peru", "pink", "plum", "powderblue", "purple",
  "rebeccapurple", "red", "rosybrown", "royalblue", "saddlebrown", "salmon", "sandybrown", "seagreen", "seashell",
  "sienna", "silver", "skyblue", "slateblue", "slategray", "slategrey", "snow", "springgreen", "steelblue", "tan", "teal",
  "thistle", "tomato", "turquoise", "violet", "wheat", "white", "whitesmoke", "yellow", "yellowgreen",
];

const HEX = /(?<![&\w#/-])#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{3,4})(?![\w-])/g;
const FUNC = /\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)\(/g;
const NAMED_RE = new RegExp(`(?<![\\w#-])(?:${NAMED.join("|")})(?![\\w-]|\\()`, "gi");

const COLOUR_PROP =
  /^(?:--[\w-]+|color|background(?:-color|-image)?|border(?:-(?:top|right|bottom|left))?(?:-color)?|outline(?:-color)?|fill|stroke|caret-color|accent-color|text-decoration(?:-color)?|column-rule(?:-color)?|stop-color|flood-color|lighting-color|box-shadow|text-shadow|filter)$/;
const RADIUS_PROP = /^border(?:-(?:top|bottom)-(?:left|right)|-(?:start|end)-(?:start|end))?-radius$/;
const SPACING_PROP = /^(?:padding|margin)(?:-(?:top|right|bottom|left|inline|block)(?:-(?:start|end))?)?$|^(?:gap|row-gap|column-gap|grid-gap)$/;

const FONT_SIZES = [
  [28, "display"],
  [20, "title"],
  [17, "heading"],
  [16, "body-lg"],
  [15, "button-touch"],
  [14, "body"],
  [13, "label"],
  [12, "small"],
  [11, "caption"],
];
const RADII = [
  [6, "xs"],
  [10, "sm"],
  [14, "md"],
  [20, "lg"],
  [28, "xl"],
  [999, "pill"],
];
const SPACES = [
  [2, "0-5"],
  [4, "1"],
  [6, "1-5"],
  [8, "2"],
  [12, "3"],
  [16, "4"],
  [20, "5"],
  [24, "6"],
  [32, "8"],
  [40, "10"],
  [48, "12"],
];

const nearest = (n, table) => table.reduce((best, row) => (Math.abs(row[0] - n) <= Math.abs(best[0] - n) ? row : best));
const toPx = (value) => {
  const m = String(value).match(/(-?\d*\.?\d+)\s*(px|rem|em|pt)?/);
  if (!m) return null;
  const n = Math.abs(Number(m[1]));
  return m[2] === "rem" || m[2] === "em" ? n * 16 : n;
};

const sizeAdvice = (value) => {
  const px = toPx(value);
  if (px === null) return "use font: var(--sb-type-body) (14px) or the token that matches the role";
  const [size, name] = nearest(px, FONT_SIZES);
  return `use font: var(--sb-type-${name}) (${size}px)`;
};
const radiusAdvice = (value) => {
  const px = toPx(value);
  const [size, name] = nearest(px ?? 14, RADII);
  return `use var(--sb-r-${name}) (${size === 999 ? "999px" : `${size}px`})`;
};
const spaceAdvice = (px) => {
  const [size, name] = nearest(px, SPACES);
  return `use var(--sb-space-${name}) (${size}px)`;
};

const isToken = (value) => /^var\(--sb-[a-z0-9-]+\)$/.test(value.trim());

function px(value) {
  return [...value.matchAll(/(-?\d*\.?\d+)px\b/g)].map((m) => Math.abs(Number(m[1])));
}

function check(prop, value, report) {
  const v = value.replace(/\s*!important\s*$/, "").trim();
  if (prop === "font-size") {
    if (isToken(v) || /^(?:inherit|initial|unset|revert|0|\d+(?:\.\d+)?%)$/.test(v)) return;
    report("font", `font-size ${v} is not a token: ${sizeAdvice(v)}`);
  } else if (prop === "font") {
    if (/^(?:inherit|initial|unset|revert)$/.test(v) || (/var\(--sb-type-/.test(v) && !/\d(?:px|em|rem|pt)\b/.test(v))) return;
    if (/\d(?:px|em|rem|pt)\b|\d\s*\//.test(v)) report("font", `font shorthand ${v} sets a raw size: ${sizeAdvice(v)}`);
  } else if (prop === "font-family") {
    if (/^var\(--sb-(?:font|mono)\)$/.test(v) || /^(?:inherit|initial|unset|revert)$/.test(v)) return;
    report("font", `font-family ${v.slice(0, 40)} is not a token: use var(--sb-font) (Outfit) or var(--sb-mono) (JetBrains Mono)`);
  } else if (RADIUS_PROP.test(prop)) {
    if (/^calc\(/.test(v) && !/\d(?:px|rem|em|pt)\b/.test(v)) return;
    const parts = v.split(/[\s/]+/).filter(Boolean);
    const bad = parts.find((p) => !(/^0$|^\d+(?:\.\d+)?%$|^(?:inherit|initial|unset|revert)$/.test(p) || /^var\(--sb-r-[a-z-]+\)$/.test(p)));
    if (bad) report("radius", `${prop} ${v} is not a token: ${radiusAdvice(bad)}`);
  } else if (SPACING_PROP.test(prop)) {
    const bad = px(v).find((n) => n !== 0 && n !== 1);
    if (bad !== undefined) report("spacing", `${prop} ${v} has a px value that is not a token: ${spaceAdvice(bad)}`);
  }
}

function checkColours(prop, value, report) {
  for (const m of value.matchAll(HEX)) {
    report("colour", `uses a raw colour (${m[0]}). Colours live only in src/ui/tokens.css: use a var(--sb-*) role such as --sb-text, --sb-card or --sb-electric`);
  }
  for (const m of value.matchAll(FUNC)) {
    report("colour", `uses a raw colour (${m[0]}...). Colours live only in src/ui/tokens.css: use a var(--sb-*) role such as --sb-text, --sb-card or --sb-electric`);
  }
  if (prop && COLOUR_PROP.test(prop)) {
    for (const m of value.matchAll(NAMED_RE)) {
      report("colour", `uses the named colour "${m[0]}". Colours live only in src/ui/tokens.css: use a var(--sb-*) role such as --sb-text, --sb-card or --sb-electric`);
    }
  }
}

const blank = (text) => text.replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, " "));
const lineOf = (text, index) => text.slice(0, index).split("\n").length;

function scanCss(text, out) {
  const covered = [];
  const faces = [...text.matchAll(/@font-face\s*\{[^}]*\}/g)].map((f) => [f.index, f.index + f[0].length]);
  for (const m of text.matchAll(/([a-zA-Z-]+)\s*:\s*([^;{}]+)(?=[;}])/g)) {
    const prop = m[1].toLowerCase();
    if (prop === "font-family" && faces.some(([a, b]) => m.index >= a && m.index < b)) continue;
    const line = lineOf(text, m.index);
    const report = (rule, message) => out.push({ line, rule, message });
    checkColours(prop, m[2], report);
    check(prop, m[2], report);
    covered.push([m.index, m.index + m[0].length]);
  }
  for (const m of text.matchAll(new RegExp(`${HEX.source}|${FUNC.source}`, "g"))) {
    if (covered.some(([a, b]) => m.index >= a && m.index < b)) continue;
    out.push({ line: lineOf(text, m.index), rule: "colour", message: `uses a raw colour (${m[0]}). Colours live only in src/ui/tokens.css: use a var(--sb-*) role such as --sb-text, --sb-card or --sb-electric` });
  }
}

const CAMEL = {
  fontSize: "font-size",
  fontFamily: "font-family",
  borderRadius: "border-radius",
  padding: "padding",
  paddingTop: "padding-top",
  paddingRight: "padding-right",
  paddingBottom: "padding-bottom",
  paddingLeft: "padding-left",
  paddingInline: "padding-inline",
  paddingBlock: "padding-block",
  margin: "margin",
  marginTop: "margin-top",
  marginRight: "margin-right",
  marginBottom: "margin-bottom",
  marginLeft: "margin-left",
  marginInline: "margin-inline",
  marginBlock: "margin-block",
  gap: "gap",
  rowGap: "row-gap",
  columnGap: "column-gap",
};

function scanTsx(text, out) {
  const seen = new Set();
  const mark = (index, rule, message) => {
    const key = `${index}:${message}`;
    if (seen.has(key)) return;
    seen.add(key);
    out.push({ line: lineOf(text, index), rule, message });
  };
  for (const m of text.matchAll(HEX)) {
    mark(m.index, "colour", `uses a raw colour (${m[0]}). Colours live only in src/ui/tokens.css: use a var(--sb-*) role such as --sb-text, --sb-card or --sb-electric`);
  }
  for (const m of text.matchAll(FUNC)) {
    mark(m.index, "colour", `uses a raw colour (${m[0]}...). Colours live only in src/ui/tokens.css: use a var(--sb-*) role such as --sb-text, --sb-card or --sb-electric`);
  }
  const named = new RegExp(`\\b(?:color|backgroundColor|background|borderColor|fill|stroke|stopColor|floodColor)\\s*[:=]\\s*["'{\`]*\\s*(${NAMED.join("|")})(?![\\w-])`, "g");
  for (const m of text.matchAll(named)) {
    mark(m.index, "colour", `uses the named colour "${m[1]}". Colours live only in src/ui/tokens.css: use a var(--sb-*) role such as --sb-text, --sb-card or --sb-electric`);
  }
  for (const m of text.matchAll(/\b([a-zA-Z]+)\s*:\s*(-?\d+(?:\.\d+)?|"[^"\n]*"|'[^'\n]*'|`[^`\n]*`)(?=\s*[,}])/g)) {
    const prop = CAMEL[m[1]];
    if (!prop) continue;
    let value = m[2];
    if (/^[-\d]/.test(value)) value = `${value}px`;
    else value = value.slice(1, -1);
    check(prop, value, (rule, message) => mark(m.index, rule, `${message} (style object ${m[1]})`));
  }
}

const GLASS_ART = /\/ui\/glass\//g;

export function scan(rel, source) {
  const text = blank(source);
  const out = [];
  for (const m of source.matchAll(GLASS_ART)) {
    out.push({ line: lineOf(source, m.index), rule: "glass-art", message: "uses glass-era art (/ui/glass/). The brand draws line icons: use <Icon name=...> from src/ui" });
  }
  if (/\.tsx?$/.test(rel)) scanTsx(text, out);
  else scanCss(text, out);
  return out;
}

export const RULES = ["colour", "font", "radius", "spacing", "glass-art"];
