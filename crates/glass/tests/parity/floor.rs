use std::collections::BTreeMap;

use serde_json::Value;

pub fn below_floor(counts: &BTreeMap<String, usize>, floor: &Value) -> Vec<String> {
    let mut found = Vec::new();
    let Some(map) = floor.as_object() else {
        return vec!["the parity floor file is not a JSON object of counts".to_string()];
    };
    for (family, want) in map {
        let want = want.as_u64().unwrap_or(0) as usize;
        let got = counts.get(family).copied().unwrap_or(0);
        if got < want {
            found.push(format!(
                "parity family {family} dropped from {want} passing cases to {got}"
            ));
        }
    }
    found
}

pub fn raised(counts: &BTreeMap<String, usize>, floor: &Value) -> Vec<String> {
    let map = floor.as_object().cloned().unwrap_or_default();
    counts
        .iter()
        .filter(|(family, got)| {
            **got > map.get(*family).and_then(Value::as_u64).unwrap_or(0) as usize
        })
        .map(|(family, got)| format!("{family}: {got}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn counts(pairs: &[(&str, usize)]) -> BTreeMap<String, usize> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn a_family_at_or_above_its_floor_is_fine() {
        let floor = json!({"rest": 65, "peek": 2});
        assert!(below_floor(&counts(&[("rest", 65), ("peek", 9)]), &floor).is_empty());
    }

    #[test]
    fn a_family_below_its_floor_is_named_with_the_old_and_new_count() {
        let floor = json!({"rest": 65, "peek": 2});
        let found = below_floor(&counts(&[("rest", 17), ("peek", 2)]), &floor);
        assert_eq!(
            found,
            vec!["parity family rest dropped from 65 passing cases to 17".to_string()]
        );
    }

    #[test]
    fn a_family_missing_from_the_run_counts_as_zero() {
        let floor = json!({"drop": 1});
        let found = below_floor(&counts(&[]), &floor);
        assert_eq!(
            found,
            vec!["parity family drop dropped from 1 passing cases to 0".to_string()]
        );
    }

    #[test]
    fn an_improvement_is_reported_so_the_floor_can_be_raised() {
        let floor = json!({"rest": 65, "peek": 2});
        assert_eq!(
            raised(&counts(&[("rest", 65), ("peek", 5)]), &floor),
            vec!["peek: 5".to_string()]
        );
    }
}
