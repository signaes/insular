//! Props bag for email templates.

use std::collections::BTreeMap;

use insular_core::{Props as CoreProps, Value};

pub use crate::error::EmailError;

/// A props bag for rendering an email template.
///
/// This is a thin newtype around [`insular_core::Props`] so the email surface
/// can offer `EmailProps::from_json` and avoid leaking the core value model into
/// caller code.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmailProps {
    inner: CoreProps,
}

impl EmailProps {
    /// Create an empty props bag.
    pub fn new() -> Self {
        Self {
            inner: BTreeMap::new(),
        }
    }

    /// Insert a value into the props bag.
    pub fn insert<K, V>(&mut self, key: K, value: V) -> &mut Self
    where
        K: Into<String>,
        V: Into<Value>,
    {
        self.inner.insert(key.into(), value.into());
        self
    }

    /// Decode props from a JSON object string.
    ///
    /// The input must be a JSON object; arrays or primitives are rejected.
    pub fn from_json(source: &str) -> Result<Self, EmailError> {
        let value = insular_core::json::decode(source).map_err(|err| EmailError::Props {
            message: err.to_string(),
        })?;

        let Value::Map(map) = value else {
            return Err(EmailError::Props {
                message: "props must be a JSON object".to_string(),
            });
        };

        Ok(Self { inner: map })
    }

    /// Borrow the underlying props map.
    pub fn inner(&self) -> &CoreProps {
        &self.inner
    }

    /// Convert into the underlying props map.
    pub fn into_inner(self) -> CoreProps {
        self.inner
    }
}

impl From<BTreeMap<String, Value>> for EmailProps {
    fn from(inner: BTreeMap<String, Value>) -> Self {
        Self { inner }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn new_is_empty() {
        assert!(EmailProps::new().inner().is_empty());
    }

    #[test]
    fn insert_adds_entries() {
        let mut props = EmailProps::new();
        props.insert("name", "Ada").insert(String::from("count"), 2);

        assert_eq!(props.inner().get("name"), Some(&Value::from("Ada")));
        assert_eq!(props.inner().get("count"), Some(&Value::from(2)));
    }

    #[test]
    fn from_json_accepts_object_and_rejects_invalid_input() {
        let valid = EmailProps::from_json(r#"{"name":"Ada"}"#).unwrap();
        assert_eq!(valid.inner().get("name"), Some(&Value::from("Ada")));

        let cases: &[(&str, &str)] = &[
            ("not-json", "unexpected character"),
            ("[]", "props must be a JSON object"),
            ("42", "props must be a JSON object"),
            ("null", "props must be a JSON object"),
        ];

        for (source, expected) in cases {
            let err = EmailProps::from_json(source).unwrap_err();
            assert!(
                matches!(err, EmailError::Props { ref message } if message.contains(expected)),
                "source {source}: {err}"
            );
        }
    }

    #[test]
    fn into_inner_returns_map() {
        let mut map = BTreeMap::new();
        map.insert("title".to_string(), Value::from("Hello"));
        let props = EmailProps::from(map.clone());

        assert_eq!(props.inner(), &map);
        assert_eq!(props.into_inner(), map);
    }
}
