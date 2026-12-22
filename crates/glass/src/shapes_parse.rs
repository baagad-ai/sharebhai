use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Num(f64),
    Str(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub fields: Vec<(String, Value)>,
}

impl Shape {
    fn text(&self, key: &str) -> Result<&str, String> {
        match self.fields.iter().find(|(k, _)| k == key) {
            Some((_, Value::Str(s))) => Ok(s),
            _ => Err(format!("missing text field `{key}`")),
        }
    }

    fn num(&self, key: &str) -> Result<f64, String> {
        match self.fields.iter().find(|(k, _)| k == key) {
            Some((_, Value::Num(n))) => Ok(*n),
            _ => Err(format!("missing number field `{key}`")),
        }
    }

    fn opt_text(&self, key: &str) -> Option<&str> {
        match self.fields.iter().find(|(k, _)| k == key) {
            Some((_, Value::Str(s))) => Some(s),
            _ => None,
        }
    }
}

pub fn parse_table(ts: &str, table: &str) -> Result<Vec<(String, Vec<Shape>)>, String> {
    let head = format!("export const {table} = {{");
    let start = ts
        .find(&head)
        .ok_or_else(|| format!("`{table}` not found"))?
        + head.len();
    let body = &ts[start..];
    let end = body
        .find("\n} as const")
        .ok_or_else(|| format!("`{table}` has no closing `}} as const`"))?;
    let mut out = Vec::new();
    for line in body[..end].lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (key, rest) = line
            .split_once(": [")
            .ok_or_else(|| format!("{table}: cannot read line `{line}`"))?;
        let list = rest
            .trim_end_matches(',')
            .strip_suffix(']')
            .ok_or_else(|| format!("{table}.{key}: the list does not close"))?;
        out.push((
            key.trim().to_string(),
            parse_objects(list).map_err(|e| format!("{table}.{key}: {e}"))?,
        ));
    }
    Ok(out)
}

fn parse_objects(list: &str) -> Result<Vec<Shape>, String> {
    let mut shapes = Vec::new();
    let mut rest = list.trim();
    while !rest.is_empty() {
        let open = rest.strip_prefix('{').ok_or("expected `{`")?;
        let close = find_close(open)?;
        shapes.push(parse_fields(&open[..close])?);
        rest = open[close + 1..].trim_start_matches([',', ' ']);
    }
    Ok(shapes)
}

fn find_close(s: &str) -> Result<usize, String> {
    let mut in_str = false;
    for (i, ch) in s.char_indices() {
        match ch {
            '"' => in_str = !in_str,
            '}' if !in_str => return Ok(i),
            _ => {}
        }
    }
    Err("object does not close".into())
}

fn parse_fields(body: &str) -> Result<Shape, String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_str = false;
    let mut pieces = Vec::new();
    for ch in body.chars() {
        match ch {
            '"' => {
                in_str = !in_str;
                cur.push(ch);
            }
            ',' if !in_str => pieces.push(std::mem::take(&mut cur)),
            _ => cur.push(ch),
        }
    }
    pieces.push(cur);
    for piece in pieces {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        let (k, v) = piece
            .split_once(':')
            .ok_or_else(|| format!("bad field `{piece}`"))?;
        let v = v.trim();
        let value = match v.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
            Some(s) => Value::Str(s.to_string()),
            None => Value::Num(v.parse::<f64>().map_err(|_| format!("bad number `{v}`"))?),
        };
        fields.push((k.trim().to_string(), value));
    }
    Ok(Shape { fields })
}

fn pascal(key: &str) -> String {
    let mut chars = key.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn rot_src(rot: Option<&str>) -> Result<String, String> {
    match rot {
        None => Ok("None".into()),
        Some(r) => {
            let n: Vec<f64> = r
                .split_whitespace()
                .map(|p| p.parse::<f64>().map_err(|_| format!("bad rotation `{r}`")))
                .collect::<Result<_, _>>()?;
            if n.len() != 3 {
                return Err(format!("rotation needs 3 numbers: `{r}`"));
            }
            Ok(format!("Some(({:?}, {:?}, {:?}))", n[0], n[1], n[2]))
        }
    }
}

pub fn emit_faces(ts: &str) -> Result<String, String> {
    let mut out = String::new();
    writeln!(
        out,
        "pub fn face_shapes(state: BhaiState) -> &'static [FaceShape] {{\n    match state {{"
    )
    .unwrap();
    for (key, shapes) in parse_table(ts, "FACE_SHAPES")? {
        let mut items = Vec::new();
        for s in &shapes {
            let kind = s.text("t")?;
            items.push(match kind {
                "eye" => format!(
                    "FaceShape::Eye {{ x: {:?}, y: {:?}, w: {:?}, h: {:?}, r: {:?}, rot: {} }}",
                    s.num("x")?,
                    s.num("y")?,
                    s.num("w")?,
                    s.num("h")?,
                    s.num("r")?,
                    rot_src(s.opt_text("rot"))?
                ),
                "disc" => format!(
                    "FaceShape::Disc {{ cx: {:?}, cy: {:?}, r: {:?} }}",
                    s.num("cx")?,
                    s.num("cy")?,
                    s.num("r")?
                ),
                "light" => format!(
                    "FaceShape::Light {{ cx: {:?}, cy: {:?}, r: {:?} }}",
                    s.num("cx")?,
                    s.num("cy")?,
                    s.num("r")?
                ),
                "stroke" => format!("FaceShape::Stroke {{ d: {:?} }}", s.text("d")?),
                other => return Err(format!("FACE_SHAPES.{key}: unknown shape `{other}`")),
            });
        }
        writeln!(
            out,
            "        BhaiState::{} => &[{}],",
            pascal(&key),
            items.join(", ")
        )
        .unwrap();
    }
    writeln!(out, "    }}\n}}").unwrap();
    Ok(out)
}

pub fn emit_icons(ts: &str) -> Result<String, String> {
    let mut out = String::new();
    writeln!(
        out,
        "pub fn icon_shapes(name: IconName) -> &'static [IconShape] {{\n    match name {{"
    )
    .unwrap();
    for (key, shapes) in parse_table(ts, "ICON_SHAPES")? {
        let mut items = Vec::new();
        for s in &shapes {
            let kind = s.text("t")?;
            items.push(match kind {
                "path" => format!("IconShape::Path {{ d: {:?} }}", s.text("d")?),
                "rect" => format!(
                    "IconShape::Rect {{ x: {:?}, y: {:?}, w: {:?}, h: {:?}, r: {:?} }}",
                    s.num("x")?,
                    s.num("y")?,
                    s.num("w")?,
                    s.num("h")?,
                    s.num("r")?
                ),
                "circle" => format!(
                    "IconShape::Circle {{ cx: {:?}, cy: {:?}, r: {:?} }}",
                    s.num("cx")?,
                    s.num("cy")?,
                    s.num("r")?
                ),
                other => return Err(format!("ICON_SHAPES.{key}: unknown shape `{other}`")),
            });
        }
        writeln!(
            out,
            "        IconName::{} => &[{}],",
            pascal(&key),
            items.join(", ")
        )
        .unwrap();
    }
    writeln!(out, "    }}\n}}").unwrap();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACES: &str = include_str!("../../../web/src/ui/Bhai/shapes.ts");
    const ICONS: &str = include_str!("../../../web/src/ui/Icon/shapes.ts");

    #[test]
    fn one_line_of_shapes_parses_into_fields() {
        let ts = "export const T = {\n  a: [{ t: \"eye\", x: 1.5, y: 2, w: 3, h: 4, r: 1, rot: \"-14 13 11.5\" }, { t: \"stroke\", d: \"M1 2q3-4 5 0\" }],\n} as const";
        let table = parse_table(ts, "T").unwrap();
        assert_eq!(table[0].0, "a");
        assert_eq!(table[0].1.len(), 2);
        assert_eq!(table[0].1[0].num("x").unwrap(), 1.5);
        assert_eq!(table[0].1[1].text("d").unwrap(), "M1 2q3-4 5 0");
    }

    #[test]
    fn a_rotation_becomes_three_numbers() {
        assert_eq!(
            rot_src(Some("-14 13 11.5")).unwrap(),
            "Some((-14.0, 13.0, 11.5))"
        );
        assert!(rot_src(Some("1 2")).is_err());
    }

    #[test]
    fn every_face_in_the_real_file_parses() {
        let table = parse_table(FACES, "FACE_SHAPES").unwrap();
        assert_eq!(table.len(), 10);
        assert!(emit_faces(FACES).unwrap().contains("BhaiState::Worried"));
    }

    #[test]
    fn every_icon_in_the_real_file_parses() {
        let table = parse_table(ICONS, "ICON_SHAPES").unwrap();
        assert!(table.len() >= 40);
        assert!(emit_icons(ICONS).unwrap().contains("IconName::Plus"));
    }

    #[test]
    fn an_unknown_shape_kind_is_named() {
        let ts = "export const FACE_SHAPES = {\n  rest: [{ t: \"blob\" }],\n} as const";
        let err = emit_faces(ts).unwrap_err();
        assert!(err.contains("blob") && err.contains("rest"), "{err}");
    }
}
