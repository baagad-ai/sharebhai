use std::collections::HashMap;
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowTok {
    pub inset: bool,
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub spread: f64,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StopTok {
    pub color: Color,
    pub pos: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RadialTok {
    pub rx: f64,
    pub ry: f64,
    pub cx: f64,
    pub cy: f64,
    pub stops: Vec<StopTok>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinearTok {
    pub angle: f64,
    pub stops: Vec<StopTok>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeTok {
    pub weight: u16,
    pub size: f64,
    pub line: f64,
    pub mono: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Color,
    Length,
    Number,
    Shadows,
    Radial,
    Linear,
    Type,
    Glow,
    Em,
}

pub const REQUIRED: &[(&str, Kind)] = &[
    ("shell", Kind::Color),
    ("shell-solid", Kind::Color),
    ("raised", Kind::Color),
    ("text", Kind::Color),
    ("soft", Kind::Color),
    ("faint", Kind::Color),
    ("electric", Kind::Color),
    ("electric-text", Kind::Color),
    ("on-electric", Kind::Color),
    ("ok", Kind::Color),
    ("bad", Kind::Color),
    ("amber", Kind::Color),
    ("face", Kind::Color),
    ("eye", Kind::Color),
    ("rim-top", Kind::Color),
    ("rim-edge", Kind::Color),
    ("sheen-opacity", Kind::Number),
    ("icon-stroke", Kind::Number),
    ("sheen", Kind::Radial),
    ("primary", Kind::Linear),
    ("glass-button", Kind::Linear),
    ("shell-drop", Kind::Shadows),
    ("primary-shadow", Kind::Shadows),
    ("glass-button-shadow", Kind::Shadows),
    ("face-glow", Kind::Glow),
    ("face-glow-ok", Kind::Glow),
    ("face-glow-bad", Kind::Glow),
    ("space-0-5", Kind::Length),
    ("space-1", Kind::Length),
    ("space-1-5", Kind::Length),
    ("space-2", Kind::Length),
    ("space-3", Kind::Length),
    ("space-4", Kind::Length),
    ("space-5", Kind::Length),
    ("space-6", Kind::Length),
    ("space-8", Kind::Length),
    ("r-xs", Kind::Length),
    ("r-sm", Kind::Length),
    ("r-md", Kind::Length),
    ("r-lg", Kind::Length),
    ("r-xl", Kind::Length),
    ("r-pill", Kind::Length),
    ("h-compact", Kind::Length),
    ("h-control", Kind::Length),
    ("icon-sm", Kind::Length),
    ("type-body", Kind::Type),
    ("type-label", Kind::Type),
    ("type-small", Kind::Type),
    ("type-mono", Kind::Type),
    ("type-heading", Kind::Type),
    ("type-title", Kind::Type),
    ("track-title", Kind::Em),
    ("card", Kind::Color),
    ("card-shadow", Kind::Shadows),
    ("line-strong", Kind::Color),
    ("electric-wash", Kind::Color),
    ("ok-wash", Kind::Color),
    ("bad-wash", Kind::Color),
    ("disabled", Kind::Color),
    ("selected-ring", Kind::Shadows),
    ("focus-ring", Kind::Shadows),
    ("glass-button-hover", Kind::Linear),
    ("primary-hover", Kind::Linear),
    ("primary-shadow-active", Kind::Shadows),
    ("space-10", Kind::Length),
    ("space-12", Kind::Length),
    ("h-touch", Kind::Length),
    ("icon", Kind::Length),
    ("h-large", Kind::Length),
    ("type-display", Kind::Type),
    ("type-body-lg", Kind::Type),
    ("track-display", Kind::Em),
    ("line", Kind::Color),
    ("scrim", Kind::Color),
    ("amber-wash", Kind::Color),
    ("type-caption", Kind::Type),
    ("track-caption", Kind::Em),
];

pub fn declarations(css: &str) -> HashMap<String, String> {
    let mut stripped = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        stripped.push_str(&rest[..start]);
        match rest[start..].find("*/") {
            Some(end) => rest = &rest[start + end + 2..],
            None => {
                rest = "";
                break;
            }
        }
    }
    stripped.push_str(rest);
    let root = match stripped.find("@media") {
        Some(at) => &stripped[..at],
        None => &stripped[..],
    };
    let mut out = HashMap::new();
    for decl in root.split(';') {
        let decl = decl.rsplit(['{', '}']).next().unwrap_or(decl).trim();
        let Some(decl) = decl.strip_prefix("--sb-") else {
            continue;
        };
        if let Some((name, value)) = decl.split_once(':') {
            out.entry(name.trim().to_string())
                .or_insert_with(|| collapse(value));
        }
    }
    out
}

fn collapse(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn resolve(decls: &HashMap<String, String>, name: &str) -> Result<String, String> {
    let mut value = decls
        .get(name)
        .ok_or_else(|| format!("--{name} is not defined"))?
        .clone();
    for _ in 0..8 {
        let Some(start) = value.find("var(--") else {
            return Ok(value);
        };
        let end = value[start..]
            .find(')')
            .map(|e| e + start)
            .ok_or_else(|| format!("--{name}: unclosed var()"))?;
        let inner = &value[start + 6..end];
        let target = inner.split(',').next().unwrap_or(inner).trim();
        let target = target.strip_prefix("sb-").unwrap_or(target);
        let replacement = resolve(decls, target)?;
        value.replace_range(start..=end, &replacement);
    }
    Err(format!("--{name}: var() nests too deeply"))
}

pub fn split_top(s: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in s.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && ((sep == ' ' && ch.is_whitespace()) || ch == sep) {
            if !cur.is_empty() {
                parts.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    parts
}

pub fn parse_color(s: &str) -> Result<Color, String> {
    let s = s.trim();
    if s == "transparent" {
        return Ok(Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0.0,
        });
    }
    if let Some(hex) = s.strip_prefix('#') {
        let digits = |range: std::ops::Range<usize>, double: bool| -> Result<u8, String> {
            let part = &hex[range];
            let part = if double {
                format!("{part}{part}")
            } else {
                part.to_string()
            };
            u8::from_str_radix(&part, 16).map_err(|_| format!("bad hex colour {s}"))
        };
        return match hex.len() {
            3 => Ok(Color {
                r: digits(0..1, true)?,
                g: digits(1..2, true)?,
                b: digits(2..3, true)?,
                a: 1.0,
            }),
            6 => Ok(Color {
                r: digits(0..2, false)?,
                g: digits(2..4, false)?,
                b: digits(4..6, false)?,
                a: 1.0,
            }),
            _ => Err(format!("bad hex colour {s}")),
        };
    }
    let inner = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'))
        .ok_or_else(|| format!("unsupported colour {s}"))?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    if parts.len() < 3 || parts.len() > 4 {
        return Err(format!("bad rgb colour {s}"));
    }
    let channel = |p: &str| -> Result<u8, String> {
        p.parse::<f64>()
            .map(|v| v.round().clamp(0.0, 255.0) as u8)
            .map_err(|_| format!("bad colour channel in {s}"))
    };
    let a = match parts.get(3) {
        Some(p) => p.parse::<f64>().map_err(|_| format!("bad alpha in {s}"))?,
        None => 1.0,
    };
    Ok(Color {
        r: channel(parts[0])?,
        g: channel(parts[1])?,
        b: channel(parts[2])?,
        a,
    })
}

pub fn parse_em(s: &str) -> Result<f64, String> {
    s.trim()
        .strip_suffix("em")
        .ok_or_else(|| format!("not an em length: {s}"))?
        .parse::<f64>()
        .map_err(|_| format!("not an em length: {s}"))
}

pub fn parse_length(s: &str) -> Result<f64, String> {
    let s = s.trim();
    let digits = s.strip_suffix("px").unwrap_or(s);
    digits
        .parse::<f64>()
        .map_err(|_| format!("not a length: {s}"))
}

fn parse_percent(s: &str) -> Result<f64, String> {
    s.trim()
        .strip_suffix('%')
        .ok_or_else(|| format!("not a percentage: {s}"))?
        .parse::<f64>()
        .map(|v| v / 100.0)
        .map_err(|_| format!("not a percentage: {s}"))
}

fn is_colour_word(word: &str) -> bool {
    word.starts_with('#') || word.starts_with("rgb") || word == "transparent"
}

pub fn parse_shadows(s: &str) -> Result<Vec<ShadowTok>, String> {
    let mut out = Vec::new();
    for layer in split_top(s, ',') {
        let mut inset = false;
        let mut lengths = Vec::new();
        let mut color = None;
        for word in split_top(&layer, ' ') {
            if word == "inset" {
                inset = true;
            } else if is_colour_word(&word) {
                color = Some(parse_color(&word)?);
            } else {
                lengths.push(parse_length(&word)?);
            }
        }
        if lengths.len() < 2 || lengths.len() > 4 {
            return Err(format!("a shadow needs 2 to 4 lengths: {layer}"));
        }
        out.push(ShadowTok {
            inset,
            x: lengths[0],
            y: lengths[1],
            blur: lengths.get(2).copied().unwrap_or(0.0),
            spread: lengths.get(3).copied().unwrap_or(0.0),
            color: color.ok_or_else(|| format!("a shadow needs a colour: {layer}"))?,
        });
    }
    if out.is_empty() {
        return Err("no shadow".into());
    }
    Ok(out)
}

pub fn parse_glow(s: &str) -> Result<ShadowTok, String> {
    let inner = s
        .trim()
        .strip_prefix("drop-shadow(")
        .and_then(|r| r.strip_suffix(')'))
        .ok_or_else(|| format!("not a drop-shadow: {s}"))?;
    let shadows = parse_shadows(inner)?;
    Ok(shadows[0])
}

fn parse_stops(parts: &[String]) -> Result<Vec<StopTok>, String> {
    let mut raw: Vec<(Color, Option<f64>)> = Vec::new();
    for part in parts {
        let words = split_top(part, ' ');
        let color = parse_color(&words[0])?;
        let pos = match words.get(1) {
            Some(p) => Some(parse_percent(p)?),
            None => None,
        };
        raw.push((color, pos));
    }
    if raw.len() < 2 {
        return Err("a gradient needs two stops".into());
    }
    let last = raw.len() - 1;
    for i in 0..raw.len() {
        if raw[i].0.a == 0.0 && raw[i].0.r == 0 && raw[i].0.g == 0 && raw[i].0.b == 0 {
            let near = if i == 0 { 1 } else { i - 1 };
            let c = raw[near].0;
            raw[i].0 = Color {
                r: c.r,
                g: c.g,
                b: c.b,
                a: 0.0,
            };
        }
    }
    let mut stops = Vec::new();
    for (i, (color, pos)) in raw.iter().enumerate() {
        let pos = pos.unwrap_or(if i == 0 {
            0.0
        } else if i == last {
            1.0
        } else {
            i as f64 / last as f64
        });
        stops.push(StopTok { color: *color, pos });
    }
    Ok(stops)
}

pub fn parse_radial(s: &str) -> Result<RadialTok, String> {
    let inner = s
        .trim()
        .strip_prefix("radial-gradient(")
        .and_then(|r| r.strip_suffix(')'))
        .ok_or_else(|| format!("not a radial gradient: {s}"))?;
    let parts = split_top(inner, ',');
    let head = split_top(&parts[0], ' ');
    if head.len() != 5 || head[2] != "at" {
        return Err(format!("expected `<rx> <ry> at <cx> <cy>`: {}", parts[0]));
    }
    Ok(RadialTok {
        rx: parse_percent(&head[0])?,
        ry: parse_percent(&head[1])?,
        cx: parse_percent(&head[3])?,
        cy: parse_percent(&head[4])?,
        stops: parse_stops(&parts[1..])?,
    })
}

pub fn parse_linear(s: &str) -> Result<LinearTok, String> {
    let inner = s
        .trim()
        .strip_prefix("linear-gradient(")
        .and_then(|r| r.strip_suffix(')'))
        .ok_or_else(|| format!("not a linear gradient: {s}"))?;
    let parts = split_top(inner, ',');
    let angle = parts[0]
        .trim()
        .strip_suffix("deg")
        .ok_or_else(|| format!("expected an angle in deg: {}", parts[0]))?
        .parse::<f64>()
        .map_err(|_| format!("bad angle: {}", parts[0]))?;
    Ok(LinearTok {
        angle,
        stops: parse_stops(&parts[1..])?,
    })
}

pub fn parse_type(s: &str) -> Result<TypeTok, String> {
    let s = s.trim();
    let mut it = s.splitn(3, ' ');
    let weight = it
        .next()
        .and_then(|w| w.parse::<u16>().ok())
        .ok_or_else(|| format!("bad font weight: {s}"))?;
    let (size, line) = it
        .next()
        .and_then(|sl| sl.split_once('/'))
        .ok_or_else(|| format!("expected size/line: {s}"))?;
    let family = it.next().unwrap_or("");
    Ok(TypeTok {
        weight,
        size: parse_length(size)?,
        line: parse_length(line)?,
        mono: family.contains("JetBrains Mono"),
    })
}

fn const_name(token: &str) -> String {
    token.replace('-', "_").to_uppercase()
}

fn color_src(c: Color) -> String {
    format!("Color::rgba({}, {}, {}, {:?})", c.r, c.g, c.b, c.a)
}

fn shadow_src(s: &ShadowTok) -> String {
    format!(
        "Shadow {{ inset: {}, x: {:?}, y: {:?}, blur: {:?}, spread: {:?}, color: {} }}",
        s.inset,
        s.x,
        s.y,
        s.blur,
        s.spread,
        color_src(s.color)
    )
}

fn stops_src(stops: &[StopTok]) -> String {
    let items: Vec<String> = stops
        .iter()
        .map(|s| format!("Stop {{ pos: {:?}, color: {} }}", s.pos, color_src(s.color)))
        .collect();
    format!("&[{}]", items.join(", "))
}

pub fn emit(css: &str) -> Result<String, String> {
    let decls = declarations(css);
    let mut out = String::new();
    for (token, kind) in REQUIRED {
        let raw = resolve(&decls, token)?;
        let fail = |why: String| format!("--{token}: {why}");
        let name = const_name(token);
        match kind {
            Kind::Color => {
                let c = parse_color(&raw).map_err(fail)?;
                writeln!(out, "pub const {name}: Color = {};", color_src(c)).unwrap();
            }
            Kind::Length => {
                let v = parse_length(&raw).map_err(fail)?;
                writeln!(out, "pub const {name}: f64 = {v:?};").unwrap();
            }
            Kind::Number => {
                let v = raw
                    .parse::<f64>()
                    .map_err(|_| fail(format!("not a number: {raw}")))?;
                writeln!(out, "pub const {name}: f64 = {v:?};").unwrap();
            }
            Kind::Shadows => {
                let list = parse_shadows(&raw).map_err(fail)?;
                let items: Vec<String> = list.iter().map(shadow_src).collect();
                writeln!(
                    out,
                    "pub const {name}: [Shadow; {}] = [{}];",
                    items.len(),
                    items.join(", ")
                )
                .unwrap();
            }
            Kind::Em => {
                let v = parse_em(&raw).map_err(fail)?;
                writeln!(out, "pub const {name}: f64 = {v:?};").unwrap();
            }
            Kind::Glow => {
                let s = parse_glow(&raw).map_err(fail)?;
                writeln!(out, "pub const {name}: Shadow = {};", shadow_src(&s)).unwrap();
            }
            Kind::Radial => {
                let g = parse_radial(&raw).map_err(fail)?;
                writeln!(
                    out,
                    "pub const {name}: Radial = Radial {{ rx: {:?}, ry: {:?}, cx: {:?}, cy: {:?}, stops: {} }};",
                    g.rx,
                    g.ry,
                    g.cx,
                    g.cy,
                    stops_src(&g.stops)
                )
                .unwrap();
            }
            Kind::Linear => {
                let g = parse_linear(&raw).map_err(fail)?;
                writeln!(
                    out,
                    "pub const {name}: Linear = Linear {{ angle: {:?}, stops: {} }};",
                    g.angle,
                    stops_src(&g.stops)
                )
                .unwrap();
            }
            Kind::Type => {
                let t = parse_type(&raw).map_err(fail)?;
                writeln!(
                    out,
                    "pub const {name}: TypeToken = TypeToken {{ weight: {}, size: {:?}, line: {:?}, mono: {} }};",
                    t.weight, t.size, t.line, t.mono
                )
                .unwrap();
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = include_str!("../../../web/src/ui/tokens.css");

    #[test]
    fn a_tracking_in_em_parses_with_its_sign() {
        assert_eq!(parse_em("-0.01em").unwrap(), -0.01);
        assert!(parse_em("4px").is_err());
    }

    #[test]
    fn a_hex_colour_parses() {
        let c = parse_color("#5b8cff").unwrap();
        assert_eq!((c.r, c.g, c.b, c.a), (0x5b, 0x8c, 0xff, 1.0));
        assert_eq!(parse_color("#fff").unwrap().g, 255);
    }

    #[test]
    fn an_rgba_colour_keeps_its_alpha() {
        let c = parse_color("rgba(12, 13, 16, 0.96)").unwrap();
        assert_eq!((c.r, c.g, c.b), (12, 13, 16));
        assert_eq!(c.a, 0.96);
    }

    #[test]
    fn a_bad_colour_is_an_error() {
        assert!(parse_color("hsl(1,2%,3%)").is_err());
        assert!(parse_color("#12").is_err());
    }

    #[test]
    fn a_two_layer_shadow_parses_with_negative_spread() {
        let s = parse_shadows("0 1px 1px rgba(0, 0, 0, 0.4), 0 26px 70px -14px rgba(0, 0, 0, 0.8)")
            .unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!((s[1].y, s[1].blur, s[1].spread), (26.0, 70.0, -14.0));
        assert!(!s[1].inset);
        assert_eq!(s[1].color.a, 0.8);
    }

    #[test]
    fn an_inset_shadow_parses() {
        let s = parse_shadows("inset 0 1px 0 rgba(255, 255, 255, 0.5)").unwrap();
        assert!(s[0].inset);
        assert_eq!(
            (s[0].x, s[0].y, s[0].blur, s[0].spread),
            (0.0, 1.0, 0.0, 0.0)
        );
    }

    #[test]
    fn the_sheen_parses_and_its_transparent_stop_takes_the_white() {
        let g = parse_radial(
            "radial-gradient(60% 100% at 50% 0%, rgba(255, 255, 255, 0.32), transparent 70%)",
        )
        .unwrap();
        assert_eq!((g.rx, g.ry, g.cx, g.cy), (0.6, 1.0, 0.5, 0.0));
        assert_eq!(g.stops[1].pos, 0.7);
        assert_eq!(g.stops[1].color.r, 255);
        assert_eq!(g.stops[1].color.a, 0.0);
        assert_eq!(g.stops[0].pos, 0.0);
    }

    #[test]
    fn a_linear_gradient_parses() {
        let g = parse_linear("linear-gradient(180deg, #9cb9ff, #5b8cff)").unwrap();
        assert_eq!(g.angle, 180.0);
        assert_eq!(g.stops.len(), 2);
        assert_eq!(g.stops[1].pos, 1.0);
    }

    #[test]
    fn a_type_shorthand_parses() {
        let t = parse_type("500 13px/18px \"Outfit\", \"Segoe UI\", sans-serif").unwrap();
        assert_eq!((t.weight, t.size, t.line, t.mono), (500, 13.0, 18.0, false));
        let m = parse_type("400 12px/18px \"JetBrains Mono\", monospace").unwrap();
        assert!(m.mono);
    }

    #[test]
    fn a_var_reference_resolves_through_another_token() {
        let css = ":root { --sb-a: var(--sb-b); --sb-b: #fff; }";
        let d = declarations(css);
        assert_eq!(resolve(&d, "a").unwrap(), "#fff");
    }

    #[test]
    fn only_the_first_definition_counts_and_media_overrides_are_ignored() {
        let css = ":root { --sb-d: 90ms; } @media (x) { :root { --sb-d: 0ms; } }";
        assert_eq!(declarations(css)["d"], "90ms");
    }

    #[test]
    fn a_missing_token_names_itself() {
        let err = emit(":root { --sb-shell: #000; }").unwrap_err();
        assert!(err.contains("--shell-solid"), "{err}");
    }

    #[test]
    fn an_unparseable_token_names_itself() {
        let css = REAL.replace("--sb-r-xl: 28px;", "--sb-r-xl: big;");
        let err = emit(&css).unwrap_err();
        assert!(err.starts_with("--r-xl:"), "{err}");
    }

    #[test]
    fn the_real_tokens_file_emits_every_required_token() {
        let src = emit(REAL).unwrap();
        for (token, _) in REQUIRED {
            assert!(
                src.contains(&format!("pub const {}:", const_name(token))),
                "{token}"
            );
        }
    }
}
