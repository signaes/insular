//! Inherent methods on [`Value`].

use super::Value;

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
