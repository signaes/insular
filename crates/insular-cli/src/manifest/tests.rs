#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use std::collections::BTreeMap;

use super::{Manifest, VersionManifest};

#[test]
fn root_manifest_parse_reports_each_field_error() {
    let cases = [
        ("[]", "manifest must be a JSON object"),
        (r#"{"version":"1"}"#, "missing `name`"),
        (r#"{"name":1,"version":"1"}"#, "`name` must be a string"),
        (r#"{"name":"a"}"#, "missing `version`"),
        (r#"{"name":"a","version":1}"#, "`version` must be a string"),
        (
            r#"{"name":"a","version":"1","dependencies":"x"}"#,
            "`dependencies` must be an array",
        ),
        (
            r#"{"name":"a","version":"1","dependencies":[1]}"#,
            "dependency at index 0 must be a string",
        ),
    ];

    for (source, expected) in cases {
        let err = Manifest::parse(source).err().unwrap();
        assert!(
            err.to_string().contains(expected),
            "expected `{expected}` in `{err}` for {source}"
        );
    }

    let manifest = Manifest::parse(r#"{"name":"a","version":"1"}"#).unwrap();
    assert_eq!(manifest.name, "a");
    assert_eq!(manifest.version, "1");
    assert!(manifest.dependencies.is_empty());

    let manifest =
        Manifest::parse(r#"{"name":"a","version":"1","dependencies":["b","c"]}"#).unwrap();
    assert_eq!(
        manifest.dependencies,
        vec!["b".to_string(), "c".to_string()]
    );
}

#[test]
fn version_manifest_parse_reports_each_field_error() {
    let cases = [
        ("[]", "version manifest must be a JSON object"),
        (r#"{"version":"1","hash":"h","files":{}}"#, "missing `name`"),
        (
            r#"{"name":1,"version":"1","hash":"h","files":{}}"#,
            "`name` must be a string",
        ),
        (r#"{"name":"a","hash":"h","files":{}}"#, "missing `version`"),
        (
            r#"{"name":"a","version":1,"hash":"h","files":{}}"#,
            "`version` must be a string",
        ),
        (r#"{"name":"a","version":"1","files":{}}"#, "missing `hash`"),
        (
            r#"{"name":"a","version":"1","hash":1,"files":{}}"#,
            "`hash` must be a string",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h"}"#,
            "missing `files`",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h","files":[]}"#,
            "`files` must be an object",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h","files":{"a":1}}"#,
            "hash for `a` must be a string",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h","files":{},"dependencies":"x"}"#,
            "`dependencies` must be an array",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h","files":{},"dependencies":[1]}"#,
            "dependency at index 0 must be a string",
        ),
    ];

    for (source, expected) in cases {
        let err = VersionManifest::parse(source).err().unwrap();
        assert!(
            err.to_string().contains(expected),
            "expected `{expected}` in `{err}` for {source}"
        );
    }

    let resolved = VersionManifest::parse(
        r#"{"name":"a","version":"1","hash":"h","files":{"a.html":"x"},"dependencies":["b"]}"#,
    )
    .unwrap();
    assert_eq!(resolved.name, "a");
    assert_eq!(resolved.version, "1");
    assert_eq!(resolved.hash, "h");
    assert_eq!(resolved.files.get("a.html").map(String::as_str), Some("x"));
    assert_eq!(resolved.dependencies, vec!["b".to_string()]);
}

#[test]
fn version_manifest_rejects_unsafe_file_names() {
    let cases = [
        "../escape.html",
        "a/../../escape.html",
        "/etc/passwd",
        "a\\b.html",
        "",
        ".",
        "./button.html",
    ];

    for file_name in cases {
        let encoded = serde_json::to_string(file_name).unwrap();
        let source =
            format!(r#"{{"name":"a","version":"1","hash":"h","files":{{{encoded}:"x"}}}}"#);
        let err = VersionManifest::parse(&source).err().unwrap();
        assert!(
            err.to_string().contains("must be a relative path"),
            "unexpected error for {file_name:?}: {err}"
        );
    }
}

#[test]
fn root_manifest_serializes_deterministically() {
    let plain = Manifest {
        name: "button".to_string(),
        version: "1.0.0".to_string(),
        dependencies: Vec::new(),
    };
    assert_eq!(plain.to_json(), r#"{"name":"button","version":"1.0.0"}"#);

    let with_deps = Manifest {
        name: "button".to_string(),
        version: "1.0.0".to_string(),
        dependencies: vec!["icon@1.0.0".to_string()],
    };
    let json = with_deps.to_json();
    assert_eq!(
        json,
        r#"{"dependencies":["icon@1.0.0"],"name":"button","version":"1.0.0"}"#
    );

    let parsed = Manifest::parse(&json).unwrap();
    assert_eq!(parsed.name, with_deps.name);
    assert_eq!(parsed.version, with_deps.version);
    assert_eq!(parsed.dependencies, with_deps.dependencies);
}

#[test]
fn version_manifest_serializes_deterministically_and_escapes() {
    let manifest = VersionManifest {
        name: "a".to_string(),
        version: "1".to_string(),
        hash: "h".to_string(),
        files: BTreeMap::from([("a.html".to_string(), "x".to_string())]),
        dependencies: vec!["b".to_string()],
    };
    let json = manifest.to_json();
    assert_eq!(
        json,
        r#"{"dependencies":["b"],"files":{"a.html":"x"},"hash":"h","name":"a","version":"1"}"#
    );

    let parsed = VersionManifest::parse(&json).unwrap();
    assert_eq!(parsed.name, manifest.name);
    assert_eq!(parsed.version, manifest.version);
    assert_eq!(parsed.hash, manifest.hash);
    assert_eq!(parsed.files, manifest.files);
    assert_eq!(parsed.dependencies, manifest.dependencies);

    let escaped = Manifest {
        name: "quote\"back\\slash\ncontrol\u{1}".to_string(),
        version: "1".to_string(),
        dependencies: Vec::new(),
    };
    let json = escaped.to_json();
    assert_eq!(
        json,
        r#"{"name":"quote\"back\\slash\ncontrol\u0001","version":"1"}"#
    );
    let parsed = Manifest::parse(&json).unwrap();
    assert_eq!(parsed.name, escaped.name);
}
