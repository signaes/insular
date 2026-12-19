//! Validation of component tag and alias names.

pub use super::html_elements::STANDARD_HTML_ELEMENTS;

/// Tag names that are reserved for Insular internals and cannot be used for
/// components or aliases.
const RESERVED_NAMES: &[&str] = &["slot", "template"];

/// Error returned when a component tag or alias name is not valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagNameError {
    /// The name was empty.
    Empty,

    /// The name contained whitespace or a path separator.
    InvalidCharacters,

    /// The name started with the reserved `insular-` prefix.
    ReservedPrefix,

    /// The name is reserved for Insular internals.
    ReservedName(String),

    /// The name collides with a standard HTML element.
    StandardHtmlElement(String),
}

impl std::fmt::Display for TagNameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "name must not be empty"),
            Self::InvalidCharacters => {
                write!(f, "name must not contain whitespace or path separators")
            }
            Self::ReservedPrefix => write!(f, "name must not start with `insular-`"),
            Self::ReservedName(name) => write!(f, "`{name}` is a reserved name"),
            Self::StandardHtmlElement(name) => write!(
                f,
                "`{name}` collides with a standard HTML element; choose a different name"
            ),
        }
    }
}

impl std::error::Error for TagNameError {}

/// Validate a user-supplied component tag or alias name.
///
/// The name must be non-empty, must not contain whitespace or path separators,
/// must not start with `insular-`, and must not collide with a reserved name
/// or a standard HTML element.
pub fn validate_tag_name(name: &str) -> Result<(), TagNameError> {
    if name.is_empty() {
        return Err(TagNameError::Empty);
    }

    if has_invalid_characters(name) {
        return Err(TagNameError::InvalidCharacters);
    }
    let lower = name.to_ascii_lowercase();

    if lower.starts_with("insular-") {
        return Err(TagNameError::ReservedPrefix);
    }

    if RESERVED_NAMES.contains(&lower.as_str()) {
        return Err(TagNameError::ReservedName(name.to_string()));
    }

    if STANDARD_HTML_ELEMENTS.contains(&lower.as_str()) {
        return Err(TagNameError::StandardHtmlElement(name.to_string()));
    }
    Ok(())
}

fn has_invalid_characters(name: &str) -> bool {
    name.chars()
        .any(|c| c.is_whitespace() || c == '/' || c == '\\')
}
