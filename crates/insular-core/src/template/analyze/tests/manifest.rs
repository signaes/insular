//! Tests for versioned component manifest parsing errors.

use std::path::Path;

use super::super::manifest::{ManifestError, parse_manifest, read_manifest};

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
        (
            ManifestError::Findings(vec![
                ManifestError::WrongType("name"),
                ManifestError::MissingField("version"),
            ]),
            "manifest `name` must be a string; manifest is missing `version`",
        ),
    ];
    for (error, expected) in plain_errors {
        assert_eq!(error.to_string(), expected);
        assert!(std::error::Error::source(&error).is_none());
    }
}

#[test]
fn parse_manifest_collects_all_field_errors_in_stable_order() {
    let cases = [
        (
            "{}",
            "manifest is missing `name`; manifest is missing `version`",
        ),
        (
            r#"{"name":1}"#,
            "manifest `name` must be a string; manifest is missing `version`",
        ),
        (
            r#"{"name":1,"version":2}"#,
            "manifest `name` must be a string; manifest `version` must be a string",
        ),
    ];

    for (source, expected) in cases {
        let err = parse_manifest(source).err().unwrap();
        assert_eq!(err.to_string(), expected, "for {source}");
    }

    assert_eq!(
        parse_manifest(r#"{"name":"a","version":"1"}"#).unwrap(),
        ("a".to_string(), "1".to_string())
    );
}

#[test]
fn parse_manifest_reports_non_object_and_invalid_json() {
    assert_eq!(
        parse_manifest("[]").err().unwrap().to_string(),
        "manifest must be a JSON object"
    );
    assert!(matches!(
        parse_manifest("{"),
        Err(ManifestError::InvalidJson(_))
    ));
}

#[test]
fn read_manifest_reports_io_error() {
    let path = Path::new("does-not-exist/manifest.json");
    assert!(matches!(read_manifest(path), Err(ManifestError::Io(_))));
}
