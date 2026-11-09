//! Expression function registry available to email templates.

use insular_core::Value;
use insular_core::expr::ExprFunctions;

/// Function registry for email templates.
///
/// Provides a small set of email-safe helpers, starting with `default`, which
/// returns its first argument when it is non-null, otherwise the second.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmailFunctions;

impl ExprFunctions for EmailFunctions {
    fn call(&self, name: &str, args: &[Value]) -> Option<Value> {
        match name {
            "default" => default(args),
            _ => None,
        }
    }
}

fn default(args: &[Value]) -> Option<Value> {
    if args.is_empty() {
        return Some(Value::Null);
    }

    let fallback = args.get(1).cloned().unwrap_or(Value::Null);
    if args[0] == Value::Null {
        Some(fallback)
    } else {
        Some(args[0].clone())
    }
}
