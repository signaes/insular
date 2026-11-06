//! Output formatting for the `insular` CLI.
//!
//! Commands can emit either human-readable text or machine-readable JSON.
//! Errors are always printed to stderr; in JSON mode they are serialized as
//! JSON so callers can parse them reliably.

use serde::Serialize;

/// Output mode selected by the `--json` flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// Human-readable text on stdout.
    Text,

    /// Single JSON object on stdout.
    Json,
}

impl Output {
    /// Create an output from the `--json` flag.
    pub fn from_json_flag(json: bool) -> Self {
        if json { Self::Json } else { Self::Text }
    }

    /// Print a serializable value.
    ///
    /// In text mode `display` is printed. In JSON mode `value` is serialized
    /// and printed as a single object.
    pub fn print<T: Serialize>(&self, display: &str, value: &T) {
        match self {
            Self::Text => println!("{display}"),
            Self::Json => match serde_json::to_string(value) {
                Ok(json) => println!("{json}"),
                Err(err) => eprintln!("error: cannot serialize output: {err}"),
            },
        }
    }

    /// Print a plain text line. In JSON mode this is a no-op; callers should
    /// use `print` with a serializable value instead.
    pub fn print_text(&self, text: &str) {
        if matches!(self, Self::Text) {
            println!("{text}");
        }
    }

    /// Print a structured error.
    ///
    /// In text mode the message is printed to stderr. In JSON mode a JSON
    /// object with `ok: false` and the message is printed to stderr.
    pub fn error(&self, message: &str) {
        match self {
            Self::Text => eprintln!("error: {message}"),
            Self::Json => {
                let err = serde_json::json!({ "ok": false, "error": message });
                eprintln!("{err}");
            }
        }
    }
}
