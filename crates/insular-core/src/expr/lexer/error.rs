//! Expression lexer error type.

/// An error produced by the expression lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexError {
    /// An unexpected character was encountered.
    UnexpectedCharacter {
        /// Byte position of the character.
        position: usize,

        /// The offending character.
        character: char,
    },

    /// A string literal was not closed.
    UnterminatedString {
        /// Byte position where the string started.
        position: usize,
    },

    /// A string escape sequence is invalid.
    InvalidEscape {
        /// Byte position where the escape started.
        position: usize,
    },

    /// A numeric literal is invalid.
    InvalidNumber {
        /// Byte position where the number started.
        position: usize,
    },
}

impl std::fmt::Display for LexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LexError::UnexpectedCharacter {
                position,
                character,
            } => {
                write!(f, "unexpected character {character:?} at byte {position}")
            }
            LexError::UnterminatedString { position } => {
                write!(f, "unterminated string starting at byte {position}")
            }
            LexError::InvalidEscape { position } => {
                write!(f, "invalid escape sequence at byte {position}")
            }
            LexError::InvalidNumber { position } => {
                write!(f, "invalid number at byte {position}")
            }
        }
    }
}

impl std::error::Error for LexError {}
