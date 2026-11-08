//! The untyped runtime value model used by `insular` templates.
//!
//! [`Value`] is a small JSON-shaped tree. It is intentionally untyped so that
//! templates can receive arbitrary data from JSON sidecars, data files, and
//! Rust code without a generated schema in v0.1.

use std::borrow::Cow;
use std::collections::BTreeMap;

pub use mrk::{Attribute, AttributeType, Element, Node, Renderable, nodes, render};

/// An untyped value in the `insular` runtime.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// JSON `null`.
    Null,

    /// A boolean.
    Bool(bool),

    /// A signed integer.
    Int(i64),

    /// A floating-point number.
    Float(f64),

    /// A string. Uses `Cow` so static literals are cheap.
    Str(Cow<'static, str>),

    /// A list of values.
    List(Vec<Value>),

    /// A map of values, sorted by key for deterministic output.
    Map(BTreeMap<String, Value>),
}

/// A map of prop names to values, passed to components and pages.
pub type Props = BTreeMap<String, Value>;

/// A collection of default and named slot content.
#[derive(Debug, Clone, Default)]
pub struct Slots {
    /// Nodes that fill the default slot.
    pub default: Vec<Node>,

    /// Nodes that fill named slots, keyed by slot name.
    pub named: BTreeMap<String, Vec<Node>>,
}

/// Errors that can occur when converting a Rust value into a [`Value`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueError {
    /// The integer value does not fit in [`Value::Int`].
    OutOfRange,
}

impl std::fmt::Display for ValueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ValueError::OutOfRange => write!(f, "integer value out of range for Value::Int"),
        }
    }
}

impl std::error::Error for ValueError {}

impl Value {
    /// Return the string payload if this value is a string.
    ///
    /// Returns `None` for all other variants.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Look up a key in a map value.
    ///
    /// Returns `None` when the value is not a map or the key is absent.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(map) => map.get(key),
            _ => None,
        }
    }

    /// Index into a list value.
    ///
    /// Returns `None` when the value is not a list or the index is out of bounds.
    pub fn index(&self, i: usize) -> Option<&Value> {
        match self {
            Value::List(list) => list.get(i),
            _ => None,
        }
    }

    /// Return `true` if the value is truthy.
    ///
    /// Truthiness follows the template contract: `Null`, zero, empty strings,
    /// and empty collections are falsy.
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Int(0) => false,
            Value::Float(f) => *f != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.is_empty(),
            Value::Map(m) => !m.is_empty(),
            _ => true,
        }
    }

    /// Stringify the value for text interpolation.
    pub fn to_text(&self) -> String {
        match self {
            Value::Null => String::new(),
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(f) => f.to_string(),
            Value::Str(s) => s.to_string(),
            Value::List(_) | Value::Map(_) => self.to_json(),
        }
    }

    /// Encode the value as compact deterministic JSON.
    pub fn to_json(&self) -> String {
        crate::json::encode(self)
    }

    /// Parse a JSON string into a value.
    pub fn from_json(input: &str) -> Result<Self, crate::json::JsonError> {
        crate::json::decode(input)
    }
}

impl From<&'static str> for Value {
    fn from(value: &'static str) -> Self {
        Value::Str(Cow::Borrowed(value))
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Value::Str(Cow::Owned(value))
    }
}

impl From<Cow<'static, str>> for Value {
    fn from(value: Cow<'static, str>) -> Self {
        Value::Str(value)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Bool(value)
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Value::Float(value)
    }
}

impl From<f32> for Value {
    fn from(value: f32) -> Self {
        Value::Float(f64::from(value))
    }
}

macro_rules! impl_int_from {
    ($($ty:ty),*) => {
        $(
            impl From<$ty> for Value {
                fn from(value: $ty) -> Self {
                    Value::Int(value as i64)
                }
            }
        )*
    };
}

impl_int_from!(i8, i16, i32, i64, isize, u8, u16, u32);

impl TryFrom<u64> for Value {
    type Error = ValueError;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        i64::try_from(value)
            .map(Value::Int)
            .map_err(|_| ValueError::OutOfRange)
    }
}

impl TryFrom<usize> for Value {
    type Error = ValueError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        i64::try_from(value)
            .map(Value::Int)
            .map_err(|_| ValueError::OutOfRange)
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        match value {
            Some(inner) => inner.into(),
            None => Value::Null,
        }
    }
}

impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(value: Vec<T>) -> Self {
        Value::List(value.into_iter().map(Into::into).collect())
    }
}

impl From<BTreeMap<String, Value>> for Value {
    fn from(value: BTreeMap<String, Value>) -> Self {
        Value::Map(value)
    }
}

/// Construct [`Value`] map and list literals.
///
/// ```
/// use insular_core::{value, Value};
///
/// let v = value![{
///     "users" => [
///         { "id" => 1, "name" => "Ada" },
///         { "id" => 2, "name" => "Grace" }
///     ]
/// }];
///
/// match v {
///     Value::Map(map) => assert_eq!(map.len(), 1),
///     _ => panic!("expected map"),
/// }
/// ```
#[macro_export]
macro_rules! value {
    // Map literal: { "key" => value, ... }
    ({ $($key:expr => $value:tt),* $(,)? }) => {{
        let mut map = ::std::collections::BTreeMap::new();
        $(
            map.insert(
                ::std::string::String::from($key),
                $crate::value!($value)
            );
        )*
        $crate::Value::Map(map)
    }};

    // List literal: [ value, ... ]
    ([ $($value:tt),* $(,)? ]) => {{
        $crate::Value::List(::std::vec![$($crate::value!($value)),*])
    }};

    // Leaf value passed through Into<Value>.
    ($value:expr) => {
        $crate::Value::from($value)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions() {
        assert_eq!(Value::from(true), Value::Bool(true));
        assert_eq!(Value::from(7i32), Value::Int(7));
        assert_eq!(Value::from("hi"), Value::Str(Cow::Borrowed("hi")));
        assert_eq!(
            Value::from(String::from("hi")),
            Value::Str(Cow::Owned(String::from("hi")))
        );
        assert_eq!(Value::from(None::<i32>), Value::Null);
        assert_eq!(Value::from(Some(7)), Value::Int(7));
        assert_eq!(
            Value::from(vec![1i32, 2]),
            Value::List(vec![Value::Int(1), Value::Int(2)])
        );
    }

    #[test]
    fn usize_overflow() {
        assert_eq!(Value::try_from(usize::MAX), Err(ValueError::OutOfRange));
    }

    #[test]
    fn get_and_index() {
        let value = value![{ "name" => "Ada", "items" => [10, 20] }];

        assert_eq!(value.get("name"), Some(&Value::Str(Cow::Borrowed("Ada"))));
        assert_eq!(value.get("missing"), None);
        assert_eq!(value.index(0), None);

        let items = value.get("items").unwrap();
        assert_eq!(items.index(0), Some(&Value::Int(10)));
    }

    #[test]
    fn truthiness() {
        let cases = [
            (Value::Null, false),
            (Value::Bool(true), true),
            (Value::Bool(false), false),
            (Value::Int(0), false),
            (Value::Int(1), true),
            (Value::Float(0.0), false),
            (Value::Float(0.5), true),
            (Value::from(""), false),
            (Value::from("x"), true),
            (Value::List(vec![]), false),
            (Value::List(vec![Value::Null]), true),
        ];

        for (value, expected) in cases {
            assert_eq!(value.is_truthy(), expected, "{value:?}");
        }
    }

    #[test]
    fn macro_builds_maps_and_lists() {
        let value = value![{
            "users" => [
                { "id" => 1, "name" => "Ada" },
                { "id" => 2, "name" => "Grace" }
            ]
        }];

        let users = value.get("users").unwrap();
        assert_eq!(
            users.index(0).unwrap().get("name"),
            Some(&Value::from("Ada"))
        );
    }
}
