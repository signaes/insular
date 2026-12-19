//! Tests for versioned component manifest parsing errors.

use std::path::Path;

use super::super::manifest::{ManifestError, read_manifest};

#[test]
fn manifest_errors_display_and_chain_sources() {
    let io_error = ManifestError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"));
    assert_eq!(io_error.to_string(), "missing");
    assert!(std::error::Error::source(&io_error).is_some());

    let json_error = ManifestError::InvalidJson(crate::JsonError::UnexpectedEnd);
    assert_eq!(json_error.to_string(), "unexpected end of JSON input");
    assert!(std::error::Error::source(&json_error).is_some());

    let plain_errors = [
        (ManifestError::NotObject, "manifest must be a JSON object"),
        (
            ManifestError::MissingField("name"),
            "manifest is missing `name`",
        ),
        (
            ManifestError::WrongType("version"),
            "manifest `version` must be a string",
        ),
    ];
    for (error, expected) in plain_errors {
        assert_eq!(error.to_string(), expected);
        assert!(std::error::Error::source(&error).is_none());
    }
}

#[test]
fn read_manifest_reports_io_error() {
    let path = Path::new("does-not-exist/manifest.json");
    assert!(matches!(read_manifest(path), Err(ManifestError::Io(_))));
}
