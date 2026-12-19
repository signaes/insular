//! Path resolution, equality, and ordering helpers for evaluation.

use std::collections::BTreeMap;

use crate::Value;
use crate::expr::ast::PathSegment;

pub(super) fn eval_path(
    segments: &[PathSegment],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
) -> Value {
    let Some((PathSegment::Ident(root), rest)) = segments.split_first() else {
        return Value::Null;
    };

    let mut current = locals.get(root).or_else(|| props.get(root)).cloned();

    for segment in rest {
        current = match (current, segment) {
            (Some(Value::Map(map)), PathSegment::Ident(key)) => map.get(key).cloned(),
            (Some(Value::List(list)), PathSegment::Index(i)) => list.get(*i).cloned(),
            _ => None,
        };
    }

    current.unwrap_or(Value::Null)
}

pub(super) fn values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) => (*a as f64) == *b,
        _ => left == right,
    }
}

pub(super) fn compare(left: &Value, right: &Value) -> Option<std::cmp::Ordering> {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => a.partial_cmp(b),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
        (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b),
        (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
        (Value::Str(a), Value::Str(b)) => Some(a.cmp(b)),
        _ => None,
    }
}
