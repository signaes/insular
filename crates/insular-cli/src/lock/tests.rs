#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::*;

#[test]
fn round_trip_empty_lock() {
    let lock = LockFile::empty();
    let json = lock.to_json();
    let parsed = LockFile::from_json(&json).unwrap();
    assert_eq!(lock, parsed);
}

#[test]
fn round_trip_with_entries() {
    let mut lock = LockFile::empty();
    lock.add_component(
        LockEntry {
            name: "button".to_string(),
            version: "1.0.0".to_string(),
            source: "https://example.com/components/button".to_string(),
            revision: None,
            hash: "sha256:abc".to_string(),
            dependents: vec!["card@1.0.0".to_string()],
        },
        &[],
    );
    lock.add_component(
        LockEntry {
            name: "card".to_string(),
            version: "1.0.0".to_string(),
            source: "https://example.com/components/card".to_string(),
            revision: None,
            hash: "sha256:def".to_string(),
            dependents: Vec::new(),
        },
        &["button@1.0.0".to_string()],
    );

    let json = lock.to_json();
    let parsed = LockFile::from_json(&json).unwrap();
    assert_eq!(lock, parsed);
}

#[test]
fn from_json_reports_each_schema_error() {
    let cases = [
        ("[]", "must be a JSON object"),
        ("{}", "missing `version`"),
        (r#"{"version":"1"}"#, "must be an integer"),
        (r#"{"version":2}"#, "unsupported lock file version"),
        (
            r#"{"version":1,"components":[]}"#,
            "`components` must be an object",
        ),
        (r#"{"version":1,"graph":[]}"#, "`graph` must be an object"),
        (
            r#"{"version":1,"graph":{"a":"b"}}"#,
            "graph entry `a` must be an array",
        ),
        (
            r#"{"version":1,"graph":{"a":[1]}}"#,
            "graph entry `a` must contain strings",
        ),
    ];

    for (source, expected) in cases {
        let err = LockFile::from_json(source).unwrap_err();
        assert!(
            err.to_string().contains(expected),
            "expected `{expected}` in `{err}` for {source}"
        );
    }
}

#[test]
fn parse_lock_entry_reports_each_field_error() {
    use super::entry::parse_lock_entry;
    use insular_core::json::decode;

    let cases = [
        ("[]", "must be an object"),
        (
            r#"{"version":"1","source":"s","hash":"h"}"#,
            "missing `name`",
        ),
        (
            r#"{"name":1,"version":"1","source":"s","hash":"h"}"#,
            "`name` must be a string",
        ),
        (
            r#"{"name":"a","source":"s","hash":"h"}"#,
            "missing `version`",
        ),
        (
            r#"{"name":"a","version":1,"source":"s","hash":"h"}"#,
            "`version` must be a string",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h"}"#,
            "missing `source`",
        ),
        (
            r#"{"name":"a","version":"1","source":1,"hash":"h"}"#,
            "`source` must be a string",
        ),
        (
            r#"{"name":"a","version":"1","source":"s","revision":1,"hash":"h"}"#,
            "`revision` must be a string",
        ),
        (
            r#"{"name":"a","version":"1","source":"s"}"#,
            "missing `hash`",
        ),
        (
            r#"{"name":"a","version":"1","source":"s","hash":1}"#,
            "`hash` must be a string",
        ),
        (
            r#"{"name":"a","version":"1","source":"s","hash":"h","dependents":1}"#,
            "`dependents` must be an array",
        ),
        (
            r#"{"name":"a","version":"1","source":"s","hash":"h","dependents":[1]}"#,
            "`dependents` must contain strings",
        ),
    ];

    for (source, expected) in cases {
        let value = decode(source).unwrap();
        let err = parse_lock_entry("k", &value).unwrap_err();
        assert!(
            err.to_string().contains(expected),
            "expected `{expected}` in `{err}` for {source}"
        );
    }

    let minimal = decode(r#"{"name":"a","version":"1","source":"s","hash":"h"}"#).unwrap();
    let entry = parse_lock_entry("k", &minimal).unwrap();
    assert_eq!(entry.revision, None);
    assert!(entry.dependents.is_empty());

    let full = decode(
        r#"{"name":"a","version":"1","source":"s","revision":"abc","hash":"h","dependents":["p"]}"#,
    )
    .unwrap();
    let entry = parse_lock_entry("k", &full).unwrap();
    assert_eq!(entry.revision.as_deref(), Some("abc"));
    assert_eq!(entry.dependents, vec!["p".to_string()]);
}

#[test]
fn round_trip_keeps_revision_and_graph() {
    let mut lock = LockFile::empty();
    lock.add_component(
        LockEntry {
            name: "button".to_string(),
            version: "1.0.0".to_string(),
            source: "git+https://example.com/ui.git#abc".to_string(),
            revision: Some("abc".to_string()),
            hash: "sha256:abc".to_string(),
            dependents: Vec::new(),
        },
        &["icon@1.0.0".to_string()],
    );
    let parsed = LockFile::from_json(&lock.to_json()).unwrap();
    assert_eq!(lock, parsed);
}

#[test]
fn load_and_save_cover_missing_and_error_paths() {
    let base = std::env::temp_dir().join(format!("insular-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();

    let missing = base.join("missing.json");
    assert_eq!(LockFile::load(&missing).unwrap(), LockFile::empty());

    let invalid_utf8 = base.join("invalid.json");
    std::fs::write(&invalid_utf8, [0xffu8]).unwrap();
    let err = LockFile::load(&invalid_utf8).unwrap_err();
    assert!(err.to_string().contains("cannot read"));

    let blocker = base.join("blocker");
    std::fs::write(&blocker, "x").unwrap();
    let create_err = LockFile::empty()
        .save(&blocker.join("nested/lock.json"))
        .unwrap_err();
    assert!(create_err.to_string().contains("cannot create"));

    let dir_target = base.join("target-dir");
    std::fs::create_dir_all(&dir_target).unwrap();
    let write_err = LockFile::empty().save(&dir_target).unwrap_err();
    assert!(write_err.to_string().contains("cannot write"));

    let good = base.join("nested/lock.json");
    LockFile::empty().save(&good).unwrap();
    assert!(good.is_file());

    let parsed = LockFile::from_json(r#"{"version":1}"#).unwrap();
    assert_eq!(parsed, LockFile::empty());

    let _ = std::fs::remove_dir_all(&base);
}
