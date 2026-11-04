//! Expression evaluator.

use std::collections::BTreeMap;

use crate::Value;
use crate::expr::ast::{Expr, PathSegment};

/// Evaluate an expression against a props bag and optional local bindings.
pub fn eval(
    expr: &Expr,
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
) -> Value {
    match expr {
        Expr::Literal(value) => value.clone(),
        Expr::Path(segments) => eval_path(segments, props, locals),
        Expr::Not(inner) => Value::Bool(!eval(inner, props, locals).is_truthy()),
        Expr::Or(left, right) => {
            let left_value = eval(left, props, locals);
            if left_value.is_truthy() {
                left_value
            } else {
                eval(right, props, locals)
            }
        }
        Expr::And(left, right) => {
            let left_value = eval(left, props, locals);
            if left_value.is_truthy() {
                eval(right, props, locals)
            } else {
                left_value
            }
        }
        Expr::Eq(left, right) => Value::Bool(values_equal(
            &eval(left, props, locals),
            &eval(right, props, locals),
        )),
        Expr::Ne(left, right) => Value::Bool(!values_equal(
            &eval(left, props, locals),
            &eval(right, props, locals),
        )),
        Expr::Lt(left, right) => Value::Bool(
            compare(&eval(left, props, locals), &eval(right, props, locals))
                == Some(std::cmp::Ordering::Less),
        ),
        Expr::Le(left, right) => Value::Bool(matches!(
            compare(&eval(left, props, locals), &eval(right, props, locals)),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        )),
        Expr::Gt(left, right) => Value::Bool(
            compare(&eval(left, props, locals), &eval(right, props, locals))
                == Some(std::cmp::Ordering::Greater),
        ),
        Expr::Ge(left, right) => Value::Bool(matches!(
            compare(&eval(left, props, locals), &eval(right, props, locals)),
            Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
        )),
        Expr::Coalesce(left, right) => {
            let left_value = eval(left, props, locals);
            if left_value == Value::Null {
                eval(right, props, locals)
            } else {
                left_value
            }
        }
    }
}

fn eval_path(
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

fn values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) => (*a as f64) == *b,
        _ => left == right,
    }
}

fn compare(left: &Value, right: &Value) -> Option<std::cmp::Ordering> {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => a.partial_cmp(b),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
        (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b),
        (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
        (Value::Str(a), Value::Str(b)) => Some(a.cmp(b)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value;

    fn parse(input: &str) -> Expr {
        crate::expr::parse(input).unwrap()
    }

    #[test]
    fn evaluates_path() {
        let expr = parse("user.name");
        let props = value![{
            "user" => { "name" => "Ada" }
        }];
        let props = match props {
            Value::Map(map) => map,
            _ => panic!("expected map"),
        };

        assert_eq!(eval(&expr, &props, &BTreeMap::new()), Value::from("Ada"));
    }

    #[test]
    fn evaluates_boolean_operators() {
        let props = BTreeMap::from([
            ("a".to_string(), Value::Bool(true)),
            ("b".to_string(), Value::Bool(false)),
        ]);

        assert_eq!(
            eval(&parse("a || b"), &props, &BTreeMap::new()),
            Value::Bool(true)
        );
        assert_eq!(
            eval(&parse("a && b"), &props, &BTreeMap::new()),
            Value::Bool(false)
        );
        assert_eq!(
            eval(&parse("!b"), &props, &BTreeMap::new()),
            Value::Bool(true)
        );
    }

    #[test]
    fn evaluates_coalesce() {
        let props = BTreeMap::from([
            ("a".to_string(), Value::Null),
            ("b".to_string(), Value::from("fallback")),
        ]);

        assert_eq!(
            eval(&parse("a ?? b"), &props, &BTreeMap::new()),
            Value::from("fallback")
        );
    }

    #[test]
    fn missing_path_returns_null() {
        let props = BTreeMap::new();
        assert_eq!(
            eval(&parse("missing"), &props, &BTreeMap::new()),
            Value::Null
        );
    }

    #[test]
    fn locals_shadow_props() {
        let mut props = BTreeMap::new();
        props.insert("name".to_string(), Value::from("props"));

        let mut locals = BTreeMap::new();
        locals.insert("name".to_string(), Value::from("locals"));

        assert_eq!(eval(&parse("name"), &props, &locals), Value::from("locals"));
    }

    #[test]
    fn compares_int_and_float() {
        let props = BTreeMap::from([
            ("n".to_string(), Value::Int(3)),
            ("f".to_string(), Value::Float(3.0)),
        ]);

        assert_eq!(
            eval(&parse("n == f"), &props, &BTreeMap::new()),
            Value::Bool(true)
        );
    }
}
