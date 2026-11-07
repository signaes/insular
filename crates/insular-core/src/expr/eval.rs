//! Expression evaluator.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::Value;
use crate::expr::ast::{Expr, PathSegment};

thread_local! {
    static FUNCTIONS: RefCell<Option<Box<dyn ExprFunctions>>> = const { RefCell::new(None) };
}

/// Install a function registry for the duration of a closure.
///
/// All [`eval`] calls inside `f` use the supplied registry. The registry is
/// cleared after `f` returns, even if it panics.
pub fn with_functions<R>(functions: Box<dyn ExprFunctions>, f: impl FnOnce() -> R) -> R {
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            FUNCTIONS.with(|cell| *cell.borrow_mut() = None);
        }
    }

    FUNCTIONS.with(|cell| *cell.borrow_mut() = Some(functions));
    let _guard = Guard;
    f()
}

/// A registry of functions available to expressions at evaluation time.
///
/// The core evaluator is agnostic about the function set; the `insular` crate
/// supplies an implementation for path helpers such as `static`, `components`,
/// and `root`.
pub trait ExprFunctions {
    /// Evaluate a function call.
    ///
    /// Returns `None` when no function with the given name exists.
    fn call(&self, name: &str, args: &[Value]) -> Option<Value>;
}

/// A function registry with no available functions.
struct NoFunctions;

impl ExprFunctions for NoFunctions {
    fn call(&self, _name: &str, _args: &[Value]) -> Option<Value> {
        None
    }
}

/// Evaluate an expression against a props bag and optional local bindings.
///
/// If a function registry was installed with [`with_functions`], calls in the
/// expression are resolved through it; otherwise calls evaluate to `Null`.
pub fn eval(
    expr: &Expr,
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
) -> Value {
    FUNCTIONS.with(|cell| {
        let borrowed = cell.borrow();
        if let Some(ref functions) = *borrowed {
            eval_with_functions(expr, props, locals, functions.as_ref())
        } else {
            eval_with_functions(expr, props, locals, &NoFunctions)
        }
    })
}

/// Evaluate an expression with a caller-supplied function registry.
pub fn eval_with_functions(
    expr: &Expr,
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    functions: &dyn ExprFunctions,
) -> Value {
    match expr {
        Expr::Literal(value) => value.clone(),
        Expr::Path(segments) => eval_path(segments, props, locals),
        Expr::Not(inner) => {
            Value::Bool(!eval_with_functions(inner, props, locals, functions).is_truthy())
        }
        Expr::Or(left, right) => {
            let left_value = eval_with_functions(left, props, locals, functions);
            if left_value.is_truthy() {
                left_value
            } else {
                eval_with_functions(right, props, locals, functions)
            }
        }
        Expr::And(left, right) => {
            let left_value = eval_with_functions(left, props, locals, functions);
            if left_value.is_truthy() {
                eval_with_functions(right, props, locals, functions)
            } else {
                left_value
            }
        }
        Expr::Eq(left, right) => Value::Bool(values_equal(
            &eval_with_functions(left, props, locals, functions),
            &eval_with_functions(right, props, locals, functions),
        )),
        Expr::Ne(left, right) => Value::Bool(!values_equal(
            &eval_with_functions(left, props, locals, functions),
            &eval_with_functions(right, props, locals, functions),
        )),
        Expr::Lt(left, right) => Value::Bool(
            compare(
                &eval_with_functions(left, props, locals, functions),
                &eval_with_functions(right, props, locals, functions),
            ) == Some(std::cmp::Ordering::Less),
        ),
        Expr::Le(left, right) => Value::Bool(matches!(
            compare(
                &eval_with_functions(left, props, locals, functions),
                &eval_with_functions(right, props, locals, functions),
            ),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        )),
        Expr::Gt(left, right) => Value::Bool(
            compare(
                &eval_with_functions(left, props, locals, functions),
                &eval_with_functions(right, props, locals, functions),
            ) == Some(std::cmp::Ordering::Greater),
        ),
        Expr::Ge(left, right) => Value::Bool(matches!(
            compare(
                &eval_with_functions(left, props, locals, functions),
                &eval_with_functions(right, props, locals, functions),
            ),
            Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
        )),
        Expr::Coalesce(left, right) => {
            let left_value = eval_with_functions(left, props, locals, functions);
            if left_value == Value::Null {
                eval_with_functions(right, props, locals, functions)
            } else {
                left_value
            }
        }
        Expr::Call { name, args } => {
            let values: Vec<Value> = args
                .iter()
                .map(|arg| eval_with_functions(arg, props, locals, functions))
                .collect();
            functions.call(name, &values).unwrap_or(Value::Null)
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
