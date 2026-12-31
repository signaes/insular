//! Expression evaluator.

mod ops;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::Value;
use crate::expr::ast::Expr;

use self::ops::{compare, eval_path, values_equal};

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
pub struct NoFunctions;

impl ExprFunctions for NoFunctions {
    fn call(&self, _name: &str, _args: &[Value]) -> Option<Value> {
        None
    }
}

/// Evaluate an expression against a props bag and optional local bindings.
///
/// Function calls in the expression evaluate to `Null` because no function
/// registry is supplied. Use [`eval_with_functions`] when calls such as
/// `static(...)` or `components(...)` need to resolve.
pub fn eval(
    expr: &Expr,
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
) -> Value {
    static NO_FUNCTIONS: NoFunctions = NoFunctions;
    eval_with_functions(expr, props, locals, &NO_FUNCTIONS)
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
        Expr::Conditional {
            test,
            consequent,
            alternate,
        } => {
            if eval_with_functions(test, props, locals, functions).is_truthy() {
                eval_with_functions(consequent, props, locals, functions)
            } else {
                eval_with_functions(alternate, props, locals, functions)
            }
        }
        Expr::Array(items) => Value::List(
            items
                .iter()
                .map(|item| eval_with_functions(item, props, locals, functions))
                .collect(),
        ),
        Expr::Object(entries) => Value::Map(
            entries
                .iter()
                .map(|(key, value)| {
                    (
                        key.clone(),
                        eval_with_functions(value, props, locals, functions),
                    )
                })
                .collect(),
        ),
        Expr::Call { name, args } => {
            let values: Vec<Value> = args
                .iter()
                .map(|arg| eval_with_functions(arg, props, locals, functions))
                .collect();
            functions.call(name, &values).unwrap_or(Value::Null)
        }
    }
}
