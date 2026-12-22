use serde_json::Value;

fn subset(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => e
            .iter()
            .all(|(k, v)| a.get(k).is_some_and(|x| subset(x, v))),
        (Value::Array(a), Value::Array(e)) => {
            a.len() == e.len() && a.iter().zip(e).all(|(x, y)| subset(x, y))
        }
        (Value::Number(a), Value::Number(e)) => a.as_f64() == e.as_f64(),
        _ => actual == expected,
    }
}

fn same(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => {
            a.len() == e.len() && e.iter().all(|(k, v)| a.get(k).is_some_and(|x| same(x, v)))
        }
        (Value::Array(a), Value::Array(e)) => {
            a.len() == e.len() && a.iter().zip(e).all(|(x, y)| same(x, y))
        }
        _ => subset(actual, expected),
    }
}

pub fn run(source: &str, call: impl Fn(&str, &[Value]) -> Value) -> usize {
    let file: Value = serde_json::from_str(source).expect("the case file is valid JSON");
    let cases = file["cases"].as_array().expect("the case file has cases");
    let mut failures = Vec::new();
    for case in cases {
        let name = case["name"].as_str().unwrap_or("?");
        let fun = case["fn"].as_str().expect("a case names its function");
        let args = case["args"].as_array().expect("a case has args");
        let actual = call(fun, args);
        let expected = &case["expected"];
        let ok = if case.get("match").and_then(Value::as_str) == Some("subset") {
            subset(&actual, expected)
        } else {
            same(&actual, expected)
        };
        if !ok {
            failures.push(format!(
                "{fun}: {name}\n  expected {expected}\n  actual   {actual}"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} shared cases failed:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
    cases.len()
}

pub fn arg<T: serde::de::DeserializeOwned>(args: &[Value], i: usize) -> T {
    serde_json::from_value(args[i].clone())
        .unwrap_or_else(|e| panic!("argument {i} does not fit: {e}: {}", args[i]))
}

pub fn out<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("the result serialises")
}
