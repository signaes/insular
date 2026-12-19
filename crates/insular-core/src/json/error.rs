//! JSON decoding error type.

/// An error produced while parsing JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    /// The input ended before a value could be completed.
    UnexpectedEnd,

    /// An unexpected character was found.
    UnexpectedCharacter {
        /// Byte position of the offending character.
        position: usize,

        /// Human-readable description of what was expected.
        expected: String,
    },

    /// A numeric literal could not be parsed.
    InvalidNumber {
        /// Byte position where the number started.
        position: usize,
    },

    /// A string escape sequence is invalid or incomplete.
    InvalidEscape {
        /// Byte position where the escape started.
        position: usize,
    },

    /// A string contains an invalid UTF-8 sequence.
    InvalidUtf8 {
        /// Byte position where the invalid sequence started.
        position: usize,
    },
}

impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JsonError::UnexpectedEnd => write!(f, "unexpected end of JSON input"),
            JsonError::UnexpectedCharacter { position, expected } => {
                write!(
                    f,
                    "unexpected character at byte {position}, expected {expected}"
                )
            }
            JsonError::InvalidNumber { position } => write!(f, "invalid number at byte {position}"),
            JsonError::InvalidEscape { position } => write!(f, "invalid escape at byte {position}"),
            JsonError::InvalidUtf8 { position } => write!(f, "invalid UTF-8 at byte {position}"),
        }
    }
}

impl std::error::Error for JsonError {}
