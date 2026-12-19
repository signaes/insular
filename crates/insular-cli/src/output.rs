//! Output formatting for the `insular` CLI.
//!
//! Commands can emit either human-readable text or machine-readable JSON.
//! Errors are always printed to stderr; in JSON mode they are serialized as
//! JSON so callers can parse them reliably.

use std::io::{self, Write};

use serde::Serialize;

struct Streams<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
}

impl Streams<'_> {
    fn emit_json(&mut self, result: Result<String, serde_json::Error>) -> io::Result<()> {
        match result {
            Ok(json) => writeln!(self.out, "{json}"),
            Err(err) => writeln!(self.err, "error: cannot serialize output: {err}"),
        }
    }
}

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
            Self::Json => {
                let mut streams = Streams {
                    out: &mut io::stdout(),
                    err: &mut io::stderr(),
                };
                let _ = streams.emit_json(serde_json::to_string(value));
            }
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
            Self::Json => eprintln!("{}", error_json(message)),
        }
    }
}

fn error_json(message: &str) -> String {
    serde_json::json!({ "ok": false, "error": message }).to_string()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn from_json_flag_selects_mode() {
        assert_eq!(Output::from_json_flag(true), Output::Json);
        assert_eq!(Output::from_json_flag(false), Output::Text);
    }

    struct FailingSerialize;

    impl Serialize for FailingSerialize {
        fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("boom"))
        }
    }

    #[test]
    fn json_serialization_failure_reports_error_to_stderr() {
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let mut streams = Streams {
            out: &mut stdout,
            err: &mut stderr,
        };
        let result = serde_json::to_string(&FailingSerialize);
        streams.emit_json(result).unwrap();
        assert!(stdout.is_empty());
        let stderr = String::from_utf8(stderr).unwrap();
        assert!(stderr.contains("error: cannot serialize output: boom"));
    }

    #[test]
    fn print_and_error_cover_both_modes() {
        let value = serde_json::json!({"ok": true});
        Output::Text.print("text line", &value);
        Output::Json.print("json line", &value);
        Output::Text.print_text("plain");
        Output::Json.print_text("ignored");
        Output::Text.error("text error");
        Output::Json.error("json error");
    }
}
