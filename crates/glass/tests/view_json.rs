use serde_json::Value;
use sharebhai_glass::Surface;

const FIXTURE: &str = include_str!("fixtures/rest-views.json");
const STRIPS: &str = include_str!("fixtures/strip-views.json");

#[test]
fn every_web_view_round_trips_through_the_native_model_unchanged() {
    let samples: Value = serde_json::from_str(FIXTURE).unwrap();
    let samples = samples.as_object().unwrap();
    assert!(samples.len() >= 10);
    for (name, web) in samples {
        let surface: Surface = serde_json::from_value(web.clone())
            .unwrap_or_else(|e| panic!("{name}: the native model cannot read the web JSON: {e}"));
        let back = serde_json::to_value(&surface).unwrap();
        assert_eq!(
            &back, web,
            "{name}: the native model writes different JSON than the web view model"
        );
    }
}

#[test]
fn a_rest_surface_is_tagged_and_camel_cased() {
    let samples: Value = serde_json::from_str(FIXTURE).unwrap();
    let busy = &samples["moving"];
    assert_eq!(busy["surface"], "rest");
    assert_eq!(busy["view"]["lead"]["state"], "busy");
    assert_eq!(busy["view"]["pct"], 42);
    let surface: Surface = serde_json::from_value(busy.clone()).unwrap();
    assert!(matches!(surface, Surface::Rest(_)));
}

#[test]
fn an_unknown_web_field_is_not_silently_dropped() {
    let mut web: Value = serde_json::from_str(FIXTURE).unwrap();
    web["rest"]["view"]["newField"] = Value::Bool(true);
    let surface: Surface = serde_json::from_value(web["rest"].clone()).unwrap();
    assert_ne!(serde_json::to_value(&surface).unwrap(), web["rest"]);
}

fn same_json(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_json(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| same_json(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn every_web_strip_round_trips_through_the_native_model_unchanged() {
    let samples: Value = serde_json::from_str(STRIPS).unwrap();
    let samples = samples.as_object().unwrap();
    assert!(samples.len() >= 8);
    for (name, web) in samples {
        let surface: Surface = serde_json::from_value(web.clone())
            .unwrap_or_else(|e| panic!("{name}: the native model cannot read the web JSON: {e}"));
        assert!(
            matches!(surface, Surface::Strip(_)),
            "{name} is not a strip"
        );
        let back = serde_json::to_value(&surface).unwrap();
        assert!(
            same_json(&back, web),
            "{name}: the native model writes different JSON than the web strip model\n{back}\n{web}"
        );
    }
}
