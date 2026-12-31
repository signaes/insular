//! Value operations for the deterministic Rust TSX evaluator.

use crate::site::tsx::TsxValue;
use std::collections::BTreeMap;

/// Convert a decoded `insular_core::Value` into a deterministic [`TsxValue`].
pub(super) fn from_core_value(value: &insular_core::Value) -> TsxValue {
    use insular_core::Value;

    match value {
        Value::Null => TsxValue::Null,
        Value::Bool(flag) => TsxValue::Boolean(*flag),
        Value::Int(number) => TsxValue::Number(number.to_string()),
        Value::Float(number) => TsxValue::Number(format_number(*number)),
        Value::Str(text) => TsxValue::String(text.to_string()),
        Value::List(items) => TsxValue::Array(items.iter().map(from_core_value).collect()),
        Value::Map(map) => TsxValue::Object(
            map.iter()
                .map(|(key, item)| (key.to_string(), from_core_value(item)))
                .collect(),
        ),
    }
}

/// Canonical text for a computed number, matching JS integer formatting.
pub(super) fn format_number(number: f64) -> String {
    if number == 0.0 {
        return "0".to_string();
    }

    if number.is_finite() && number.fract() == 0.0 && number.abs() <= 9_007_199_254_740_991.0 {
        return format!("{}", number as i64);
    }

    format!("{number}")
}

/// Parse a [`TsxValue::Number`] back into an `f64`.
pub(super) fn parse_number(number: &str) -> Result<f64, String> {
    number
        .parse::<f64>()
        .map_err(|_| format!("invalid number literal `{number}`"))
}

/// JavaScript-like truthiness used by the evaluator.
pub(super) fn truthy(value: &TsxValue) -> bool {
    match value {
        TsxValue::Null => false,
        TsxValue::Boolean(flag) => *flag,
        TsxValue::Number(text) => parse_number(text).map(|n| n != 0.0).unwrap_or(true),
        TsxValue::String(text) => !text.is_empty(),
        TsxValue::Array(_) | TsxValue::Object(_) => true,
    }
}

/// Text conversion used by template literals and `String(...)`.
pub(super) fn to_text(value: &TsxValue) -> String {
    match value {
        TsxValue::Null => "null".to_string(),
        TsxValue::Boolean(flag) => flag.to_string(),
        TsxValue::Number(text) => text.clone(),
        TsxValue::String(text) => text.clone(),
        TsxValue::Array(items) => items
            .iter()
            .map(|item| match item {
                TsxValue::Null => String::new(),
                other => to_text(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        TsxValue::Object(_) => "[object Object]".to_string(),
    }
}

/// Structural equality for the evaluator.
pub(super) fn values_equal(left: &TsxValue, right: &TsxValue) -> bool {
    left == right
}
pub(super) fn compare(left: &TsxValue, right: &TsxValue) -> Result<std::cmp::Ordering, String> {
    match (left, right) {
        (TsxValue::Number(a), TsxValue::Number(b)) => {
            let a = parse_number(a)?;
            let b = parse_number(b)?;
            a.partial_cmp(&b)
                .ok_or_else(|| "cannot compare non-finite numbers".to_string())
        }
        (TsxValue::String(a), TsxValue::String(b)) => Ok(a.cmp(b)),
        _ => Err("relational comparison requires two numbers or two strings".to_string()),
    }
}

/// Access a property on an object; missing keys evaluate to `null`.
pub(super) fn property(value: &TsxValue, key: &str) -> Result<TsxValue, String> {
    match value {
        TsxValue::Object(map) => Ok(map.get(key).cloned().unwrap_or(TsxValue::Null)),
        _ => Err(format!("cannot read property `{key}` of non-object value")),
    }
}

/// Access a computed property on an object or array.
pub(super) fn computed_index(value: &TsxValue, index: &TsxValue) -> Result<TsxValue, String> {
    match (value, index) {
        (TsxValue::Object(map), TsxValue::String(key)) => {
            Ok(map.get(key.as_str()).cloned().unwrap_or(TsxValue::Null))
        }
        (TsxValue::Array(items), TsxValue::Number(text)) => {
            let parsed = parse_number(text)?;
            if parsed.fract() != 0.0 || parsed < 0.0 {
                return Ok(TsxValue::Null);
            }
            Ok(items
                .get(parsed as usize)
                .cloned()
                .unwrap_or(TsxValue::Null))
        }
        _ => Err("computed member access requires an object with a string key or an array with a numeric index".to_string()),
    }
}

/// Build an object with sorted keys from pairs.
pub(super) fn object(entries: Vec<(&str, TsxValue)>) -> TsxValue {
    TsxValue::Object(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect::<BTreeMap<_, _>>(),
    )
}

/// Convert a scalar to a number for arithmetic.
pub(super) fn as_number(value: &TsxValue) -> Result<f64, String> {
    match value {
        TsxValue::Number(text) => parse_number(text),
        TsxValue::Boolean(flag) => Ok(if *flag { 1.0 } else { 0.0 }),
        TsxValue::Null => Ok(0.0),
        TsxValue::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Ok(0.0);
            }
            parse_number(trimmed)
        }
        TsxValue::Array(_) | TsxValue::Object(_) => {
            Err("cannot convert collection to number".to_string())
        }
    }
}
