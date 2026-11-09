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
