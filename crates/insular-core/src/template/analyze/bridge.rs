//! Validation of `:bridge` directives and their JSON values.

use super::analyzer::Analyzer;

pub(super) fn validate_bridge_element(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
) {
    if !is_bridge_element(&el.name) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &el.span,
            "`:bridge` is only allowed on `<a>` and `<form>` elements",
        ));
    }
}

fn is_bridge_element(name: &str) -> bool {
    name == "a" || name == "form"
}

/// Error returned when a `:bridge` directive value is not valid JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BridgeValueError {
    /// The value was not valid JSON.
    InvalidJson(crate::JsonError),
}

impl std::fmt::Display for BridgeValueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidJson(err) => write!(f, "`:bridge` value is not valid JSON: {err}"),
        }
    }
}

impl std::error::Error for BridgeValueError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidJson(err) => Some(err),
        }
    }
}

pub(super) fn validate_bridge_value(value: &str) -> Result<(), BridgeValueError> {
    let trimmed = value.trim();

    if trimmed.is_empty() || !trimmed.starts_with('{') {
        return Ok(());
    }

    crate::json::decode(trimmed)
        .map(|_| ())
        .map_err(BridgeValueError::InvalidJson)
}
