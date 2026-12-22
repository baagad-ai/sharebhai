use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metrics {
    pub outside_worst: f64,
    pub inside_worst: f64,
    pub shadow_mean: f64,
    pub shadow_max: f64,
    pub shadow_corner_max: f64,
    pub text_runs: usize,
    pub controls: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaseResult {
    pub surface: String,
    pub state: String,
    pub scale: String,
    pub failures: Vec<String>,
    pub pending: Option<String>,
    pub metrics: Option<Metrics>,
    pub diff: Option<String>,
}

impl CaseResult {
    pub fn passed(&self) -> bool {
        self.failures.is_empty() && self.pending.is_none()
    }

    pub fn failed(&self) -> bool {
        !self.failures.is_empty()
    }
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn html(cases: &[CaseResult], commit: &str) -> String {
    let passed = cases.iter().filter(|c| c.passed()).count();
    let mut rows = String::new();
    for c in cases {
        let m = c.metrics.clone().unwrap_or_default();
        let figures = if c.metrics.is_some() {
            format!(
                "<td>{:.3}%</td><td>{:.2}%</td><td>{:.2} / {:.0} / {:.0}</td><td>{} / {}</td>",
                m.outside_worst * 100.0,
                m.inside_worst * 100.0,
                m.shadow_mean,
                m.shadow_max,
                m.shadow_corner_max,
                m.text_runs,
                m.controls
            )
        } else {
            "<td colspan=\"4\">not compared</td>".to_string()
        };
        let why = if let Some(note) = &c.pending {
            escape(note)
        } else if c.failures.is_empty() {
            String::new()
        } else {
            let items: String = c
                .failures
                .iter()
                .map(|f| format!("<li>{}</li>", escape(f)))
                .collect();
            format!("<ul>{items}</ul>")
        };
        let (class, label) = if c.pending.is_some() {
            ("pending", "no golden")
        } else if c.passed() {
            ("pass", "pass")
        } else {
            ("fail", "FAIL")
        };
        let diff = match &c.diff {
            Some(name) => format!(
                "<a href=\"{0}\"><img src=\"{0}\" loading=\"lazy\" alt=\"oracle, native and diff for {1}\"></a>",
                escape(name),
                escape(&c.state)
            ),
            None => String::new(),
        };
        rows.push_str(&format!(
            "<tr class=\"{}\"><th>{}@{}</th><td>{}</td><td>{}</td>{}<td>{}</td><td>{}</td></tr>\n",
            class,
            escape(&c.state),
            escape(&c.scale),
            escape(&c.surface),
            label,
            figures,
            why,
            diff
        ));
    }
    format!(
        "<!doctype html>\n<html lang=\"en\"><meta charset=\"utf-8\"><title>native parity</title>\n\
<style>body{{font:14px system-ui;margin:24px;background:#111;color:#eee}}table{{border-collapse:collapse;width:100%}}\
td,th{{border:1px solid #333;padding:6px 8px;vertical-align:top;text-align:left}}tr.fail th{{color:#ff8a80}}tr.pass th{{color:#9ccc65}}tr.pending th{{color:#ffd54f}}\
img{{max-width:640px;image-rendering:pixelated;background:#222}}ul{{margin:0;padding-left:18px}}</style>\n\
<h1>native parity</h1><p>commit {}: {} of {} cases pass. Columns: worst outside-text pixels differing, worst inside-text pixels differing, \
shadow alpha error (mean / worst pixel away from the corners / worst pixel at the rounded corners, out of 255), text runs and controls checked. Images: oracle, native, diff, over the wallpaper.</p>\n\
<table><tr><th>case</th><th>surface</th><th>result</th><th>outside</th><th>inside</th><th>shadow</th><th>boxes</th><th>why</th><th>diff</th></tr>\n{}</table></html>\n",
        escape(commit),
        passed,
        cases.len(),
        rows
    )
}

pub fn summary_row(cases: &[CaseResult], commit: &str, at_unix: u64) -> Value {
    let compared: Vec<&Metrics> = cases.iter().filter_map(|c| c.metrics.as_ref()).collect();
    let worst = |f: fn(&Metrics) -> f64| compared.iter().map(|m| f(m)).fold(0.0, f64::max);
    let failed = cases.iter().filter(|c| c.failed()).count();
    let pending = cases.iter().filter(|c| c.pending.is_some()).count();
    let mut by_surface = serde_json::Map::new();
    for c in cases {
        let entry = by_surface
            .entry(c.surface.clone())
            .or_insert_with(|| json!({"cases": 0, "failed": 0}));
        entry["cases"] = json!(entry["cases"].as_u64().unwrap_or(0) + 1);
        if c.failed() {
            entry["failed"] = json!(entry["failed"].as_u64().unwrap_or(0) + 1);
        }
    }
    json!({
        "bySurface": by_surface,
        "atUnix": at_unix,
        "commit": commit,
        "cases": cases.len(),
        "passed": cases.len() - failed - pending,
        "failed": failed,
        "pending": pending,
        "compared": compared.len(),
        "worstOutsidePct": worst(|m| m.outside_worst) * 100.0,
        "worstInsidePct": worst(|m| m.inside_worst) * 100.0,
        "worstShadowMean": worst(|m| m.shadow_mean),
        "worstShadowMax": worst(|m| m.shadow_max),
        "worstShadowCornerMax": worst(|m| m.shadow_corner_max),
        "verdict": if failed == 0 { "pass" } else { "fail" },
    })
}

pub fn append_row(path: &Path, row: Value) -> Result<(), String> {
    let mut rows = match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Array(rows)) => rows,
            Ok(_) => return Err(format!("{} is not a JSON array", path.display())),
            Err(e) => return Err(format!("{} is not valid JSON: {e}", path.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("could not read {}: {e}", path.display())),
    };
    rows.push(row);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?;
    std::fs::write(path, text + "\n")
        .map_err(|e| format!("could not write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(state: &str, failures: &[&str], outside: f64) -> CaseResult {
        CaseResult {
            surface: if state.starts_with("peek") {
                "peek"
            } else {
                "rest"
            }
            .into(),
            state: state.into(),
            scale: "1".into(),
            failures: failures.iter().map(|s| s.to_string()).collect(),
            pending: None,
            metrics: Some(Metrics {
                outside_worst: outside,
                shadow_mean: 1.5,
                ..Metrics::default()
            }),
            diff: None,
        }
    }

    #[test]
    fn escaping_covers_markup_characters() {
        assert_eq!(
            escape("<a href=\"x\">&"),
            "&lt;a href=&quot;x&quot;&gt;&amp;"
        );
    }

    #[test]
    fn the_report_lists_every_case_and_escapes_the_reasons() {
        let page = html(
            &[
                case("rest", &[], 0.0),
                case("busy-one", &["a <b> failed"], 0.5),
            ],
            "abc1234",
        );
        assert!(page.contains("1 of 2 cases pass"));
        assert!(page.contains("busy-one@1"));
        assert!(page.contains("a &lt;b&gt; failed"));
        assert!(!page.contains("<b>"));
    }

    #[test]
    fn the_summary_row_takes_the_worst_figures() {
        let row = summary_row(&[case("a", &[], 0.001), case("b", &["x"], 0.004)], "abc", 5);
        assert_eq!(row["failed"], 1);
        assert_eq!(row["verdict"], "fail");
        assert!((row["worstOutsidePct"].as_f64().unwrap() - 0.4).abs() < 1e-9);
    }

    #[test]
    fn the_summary_row_counts_cases_and_failures_per_surface() {
        let row = summary_row(
            &[
                case("a", &[], 0.0),
                case("peek-a", &["x"], 0.0),
                case("peek-b", &[], 0.0),
            ],
            "abc",
            5,
        );
        assert_eq!(row["bySurface"]["rest"]["cases"], 1);
        assert_eq!(row["bySurface"]["peek"]["cases"], 2);
        assert_eq!(row["bySurface"]["peek"]["failed"], 1);
        assert_eq!(row["bySurface"]["rest"]["failed"], 0);
    }

    #[test]
    fn appending_creates_then_extends_the_file() {
        let dir = std::env::temp_dir().join(format!("native-diff-test-{}", std::process::id()));
        let file = dir.join("native-diff.json");
        let _ = std::fs::remove_dir_all(&dir);
        append_row(&file, json!({"n": 1})).unwrap();
        append_row(&file, json!({"n": 2})).unwrap();
        let rows: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(rows.as_array().unwrap().len(), 2);
        assert_eq!(rows[1]["n"], 2);
        std::fs::write(&file, "{}").unwrap();
        assert!(append_row(&file, json!({})).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pending_golden_shows_as_no_golden_and_is_not_a_failure() {
        let mut pending = case("opening", &[], 0.0);
        pending.metrics = None;
        pending.pending = Some("no golden yet".into());
        let page = html(&[pending.clone(), case("rest", &[], 0.0)], "abc");
        assert!(page.contains("no golden"));
        assert!(page.contains("no golden yet"));
        assert!(page.contains("1 of 2 cases pass"));
        let row = summary_row(&[pending, case("rest", &[], 0.0)], "abc", 1);
        assert_eq!(row["pending"], 1);
        assert_eq!(row["failed"], 0);
        assert_eq!(row["passed"], 1);
        assert_eq!(row["verdict"], "pass");
    }
}
