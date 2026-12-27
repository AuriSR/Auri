//! The settings of an add-on: what it declares, checked against what is kept.

use auri_addon::proto::{SettingDecl, SettingKind};
use serde_json::Value;
use std::collections::BTreeMap;

/// The longest text a setting may hold.
const MAX_TEXT: usize = 1000;

/// Whether `value` is one the setting can have.
pub fn fits(setting: &SettingDecl, value: &Value) -> bool {
    match (&setting.kind, value) {
        (SettingKind::Toggle, Value::Bool(_)) => true,
        (SettingKind::Choice { choices }, Value::String(chosen)) => choices.iter().any(|c| c.value == *chosen),
        (SettingKind::Number { min, max }, Value::Number(n)) => n.as_i64().is_some_and(|n| (*min..=*max).contains(&n)),
        (SettingKind::Decimal { min, max, places }, Value::Number(n)) => n.as_f64().is_some_and(|n| {
            // Half of the last place is allowed for: the number was written with a point.
            let scaled = n * 10f64.powi(i32::from((*places).min(6)));
            scaled.is_finite() && scaled >= *min as f64 - 0.5 && scaled <= *max as f64 + 0.5
        }),
        (SettingKind::Text, Value::String(text)) => text.chars().count() <= MAX_TEXT && !text.chars().any(char::is_control),
        _ => false,
    }
}

/// Of what is kept for an add-on, what its settings can have and differs
/// from their defaults: what the add-on is told, and what is kept on.
pub fn kept(declared: &[SettingDecl], values: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    declared
        .iter()
        .filter_map(|setting| {
            let value = values.get(&setting.key)?;
            (fits(setting, value) && *value != setting.default).then(|| (setting.key.clone(), value.clone()))
        })
        .collect()
}

/// The value of each setting declared, as it is now: what is kept, or its default.
pub fn current(declared: &[SettingDecl], values: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    declared
        .iter()
        .map(|setting| {
            let value = values.get(&setting.key).filter(|v| fits(setting, v)).unwrap_or(&setting.default);
            (setting.key.clone(), value.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use auri_addon::proto::Choice;
    use serde_json::json;

    fn declared() -> Vec<SettingDecl> {
        let setting = |key: &str, kind: SettingKind, default: Value| SettingDecl { key: key.into(), label: key.into(), description: String::new(), kind, default };
        let choices = vec![Choice { value: "a".into(), label: "A".into() }, Choice { value: "b".into(), label: "B".into() }];
        vec![
            setting("loud", SettingKind::Toggle, json!(false)),
            setting("voice", SettingKind::Choice { choices }, json!("a")),
            setting("count", SettingKind::Number { min: 1, max: 9 }, json!(3)),
            setting("greeting", SettingKind::Text, json!("Hello")),
        ]
    }

    #[test]
    fn a_value_fits_the_kind_and_the_bounds_of_its_setting() {
        let d = declared();
        assert!(fits(&d[0], &json!(true)) && !fits(&d[0], &json!("true")) && !fits(&d[0], &json!(1)));
        assert!(fits(&d[1], &json!("b")) && !fits(&d[1], &json!("c")) && !fits(&d[1], &json!(true)));
        assert!(fits(&d[2], &json!(1)) && fits(&d[2], &json!(9)) && !fits(&d[2], &json!(0)) && !fits(&d[2], &json!(10)) && !fits(&d[2], &json!(2.5)));
        assert!(fits(&d[3], &json!("")) && !fits(&d[3], &json!("a\nb")) && !fits(&d[3], &json!("x".repeat(1001))));
    }

    #[test]
    fn only_what_fits_and_differs_from_the_default_is_kept() {
        let d = declared();
        let values: BTreeMap<String, Value> =
            [("loud", json!(true)), ("voice", json!("a")), ("count", json!(99)), ("gone", json!(1))].map(|(k, v)| (k.to_string(), v)).into();
        assert_eq!(kept(&d, &values), [("loud".to_string(), json!(true))].into());
        let now = current(&d, &values);
        assert_eq!((now["loud"].clone(), now["voice"].clone(), now["count"].clone(), now["greeting"].clone()), (json!(true), json!("a"), json!(3), json!("Hello")));
        assert!(!now.contains_key("gone"));
    }
}
