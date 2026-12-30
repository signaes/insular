use super::*;

#[test]
fn hashes_are_reproducible() {
    let bytes = b"hello";
    assert_eq!(content_hash(bytes), content_hash(bytes));
}

#[test]
fn rewrite_replaces_logical_urls() {
    let mut urls = BTreeMap::new();
    urls.insert(
        "/img/logo.png".to_string(),
        "/static/img/logo.a1b2c3d4.png".to_string(),
    );
    let manifest = AssetManifest {
        urls,
        compiled: BTreeMap::new(),
    };

    let input = r#"<img src="/img/logo.png">"#;
    assert_eq!(
        manifest.rewrite_refs(input),
        r#"<img src="/static/img/logo.a1b2c3d4.png">"#
    );
}

#[test]
fn asset_url_resolves_original_variant() {
    let mut urls = BTreeMap::new();
    urls.insert(
        "/static/images/hero.jpg".to_string(),
        "/static/images/hero.a1b2c3d4.jpg".to_string(),
    );
    let manifest = AssetManifest {
        urls,
        compiled: BTreeMap::new(),
    };

    assert_eq!(
        manifest.asset_url("images/hero.jpg", None, None),
        Some("/static/images/hero.a1b2c3d4.jpg")
    );
}

#[test]
fn asset_url_resolves_width_and_format_variant() {
    let mut urls = BTreeMap::new();
    urls.insert(
        "/static/images/hero.800.webp".to_string(),
        "/static/images/hero.800.a1b2c3d4.webp".to_string(),
    );
    let manifest = AssetManifest {
        urls,
        compiled: BTreeMap::new(),
    };

    assert_eq!(
        manifest.asset_url("images/hero.jpg", Some(800), Some("webp")),
        Some("/static/images/hero.800.a1b2c3d4.webp")
    );
}

#[test]
fn asset_url_preserves_subdirectories() {
    let mut urls = BTreeMap::new();
    urls.insert(
        "/static/images/projects/2026/cover.800.webp".to_string(),
        "/static/images/projects/2026/cover.800.a1b2c3d4.webp".to_string(),
    );
    let manifest = AssetManifest {
        urls,
        compiled: BTreeMap::new(),
    };

    assert_eq!(
        manifest.asset_url("images/projects/2026/cover.jpg", Some(800), Some("webp")),
        Some("/static/images/projects/2026/cover.800.a1b2c3d4.webp")
    );
}

#[test]
fn asset_url_returns_none_for_missing_variant() {
    let manifest = AssetManifest {
        urls: BTreeMap::new(),
        compiled: BTreeMap::new(),
    };

    assert_eq!(manifest.asset_url("images/hero.jpg", None, None), None);
}

#[test]
fn asset_function_records_missing_asset() {
    let manifest = AssetManifest {
        urls: BTreeMap::new(),
        compiled: BTreeMap::new(),
    };
    let functions = AssetFunctions::new(manifest, UrlStyle::Pretty);

    let result = functions.call("asset", &[Value::from("images/missing.jpg")]);
    assert_eq!(result, Some(Value::Null));
    assert_eq!(functions.take_missing(), vec!["images/missing.jpg"]);
}

#[test]
fn rewrite_does_not_partial_match_hashed_url() {
    let mut urls = BTreeMap::new();
    urls.insert(
        "/img/logo.png".to_string(),
        "/static/img/logo.a1b2c3d4.png".to_string(),
    );
    let manifest = AssetManifest {
        urls,
        compiled: BTreeMap::new(),
    };

    let input = r#"<img src="/static/img/logo.a1b2c3d4.png">"#;
    assert_eq!(manifest.rewrite_refs(input), input);
}

#[test]
fn asset_functions_cover_url_helpers_and_argument_parsing() {
    let manifest = AssetManifest {
        urls: BTreeMap::new(),
        compiled: BTreeMap::new(),
    };
    let functions = AssetFunctions::new(manifest, UrlStyle::Pretty);
    let props = BTreeMap::new();

    assert_eq!(
        functions.rewrite_markdown_url("https://example.com/a.png", &props),
        "https://example.com/a.png"
    );

    assert_eq!(functions.rewrite_markdown_url("static(", &props), "static(");
    assert_eq!(
        functions.rewrite_markdown_url("static('missing.png')", &props),
        "static('missing.png')"
    );
    assert_eq!(
        functions.rewrite_markdown_url("/static/foo.png", &props),
        "/static/foo.png"
    );
    assert_eq!(
        functions.rewrite_markdown_url("static/foo.png", &props),
        "static/foo.png"
    );
    let missing = functions.take_missing();
    assert!(missing.contains(&"static(".to_string()), "{missing:?}");
    assert!(missing.contains(&"static('missing.png')".to_string()));
    assert!(missing.contains(&"/static/foo.png".to_string()));
    assert!(missing.contains(&"/static/foo.png".to_string()));

    assert_eq!(
        functions.call("static", &[Value::from("missing.png")]),
        Some(Value::Null)
    );
    assert_eq!(
        functions.call("components", &[Value::from("missing.css")]),
        Some(Value::Null)
    );
    assert_eq!(
        functions.call(
            "asset",
            &[
                Value::from("images/hero.jpg"),
                Value::Int(800),
                Value::from("webp")
            ]
        ),
        Some(Value::Null)
    );
    assert_eq!(
        functions.call(
            "asset",
            &[
                Value::from("images/hero.jpg"),
                Value::Float(800.0),
                Value::Int(1)
            ]
        ),
        Some(Value::Null)
    );
    assert_eq!(
        functions.call(
            "asset",
            &[
                Value::from("images/hero.jpg"),
                Value::from("bad"),
                Value::Null
            ]
        ),
        Some(Value::Null)
    );
    assert_eq!(functions.call("unknown", &[]), None);
    assert_eq!(functions.call("static", &[Value::Int(1)]), None);
    let missing = functions.take_missing();
    assert!(missing.contains(&"missing.png".to_string()));
    assert!(missing.contains(&"missing.css".to_string()));
    assert!(missing.contains(&"images/hero.jpg".to_string()));
}

#[test]
fn manifest_helpers_cover_component_output_path_and_trailing_token() {
    let manifest = AssetManifest {
        urls: BTreeMap::from([(
            "/components/card.css".to_string(),
            "/components/card.a1b2.css".to_string(),
        )]),
        compiled: BTreeMap::new(),
    };

    assert_eq!(
        manifest.component_output_path("card", "css"),
        Some(PathBuf::from("components/card.a1b2.css"))
    );
    assert_eq!(manifest.component_output_path("missing", "css"), None);
    assert_eq!(
        manifest.rewrite_refs("/components/card.css"),
        "/components/card.a1b2.css"
    );
}

#[test]
fn hashed_path_covers_extensionless_and_empty_names() {
    assert_eq!(
        hashed_path(Path::new("static/README"), "abc"),
        PathBuf::from("static/README.abc")
    );
    assert_eq!(
        hashed_path(Path::new("/"), "abc"),
        PathBuf::from("asset.abc")
    );
}

#[test]
fn asset_logical_url_uses_png_for_png_sources() {
    assert_eq!(
        super::helpers::asset_logical_url("images/hero.png", None, None),
        Some("/static/images/hero.png".to_string())
    );
    assert_eq!(
        super::helpers::asset_logical_url("images/hero.png", Some(400), Some("webp")),
        Some("/static/images/hero.400.webp".to_string())
    );
}

fn assets_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("insular-assets-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn manifest_build_skips_extensionless_and_js_with_ts_sibling() {
    let dir = assets_temp_dir("scan");
    std::fs::create_dir_all(dir.join("components")).unwrap();
    std::fs::write(dir.join("components/README"), "readme").unwrap();
    std::fs::write(
        dir.join("components/card.ts"),
        "export const x: number = 1;",
    )
    .unwrap();
    std::fs::write(dir.join("components/card.js"), "export const x = 1;").unwrap();

    let manifest = AssetManifest::build(&dir, &dir.join("components"), &BTreeMap::new()).unwrap();
    assert!(manifest.logical_urls().contains_key("/components/card.js"));
    assert!(manifest.compiled_js("/components/card.js").is_some());
    assert_eq!(manifest.logical_urls().len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manifest_build_reports_component_read_and_compile_errors() {
    use std::os::unix::fs::PermissionsExt;

    let dir = assets_temp_dir("scan-errors");
    std::fs::create_dir_all(dir.join("components")).unwrap();

    std::fs::write(dir.join("components/card.ts"), "export const x = 1;").unwrap();
    std::fs::set_permissions(
        dir.join("components/card.ts"),
        std::fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    let err = AssetManifest::build(&dir, &dir.join("components"), &BTreeMap::new()).unwrap_err();
    assert!(err.to_string().contains("cannot read component TypeScript"));
    std::fs::set_permissions(
        dir.join("components/card.ts"),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();

    std::fs::write(dir.join("components/card.ts"), "const = ;").unwrap();
    let err = AssetManifest::build(&dir, &dir.join("components"), &BTreeMap::new()).unwrap_err();
    assert!(
        err.to_string()
            .contains("cannot compile component TypeScript")
    );
    std::fs::remove_file(dir.join("components/card.ts")).unwrap();

    std::fs::write(dir.join("components/card.css"), ".a {}").unwrap();
    std::fs::set_permissions(
        dir.join("components/card.css"),
        std::fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    let err = AssetManifest::build(&dir, &dir.join("components"), &BTreeMap::new()).unwrap_err();
    assert!(err.to_string().contains("cannot read component asset"));
    std::fs::set_permissions(
        dir.join("components/card.css"),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manifest_write_assets_json_reports_io_error() {
    let manifest = AssetManifest {
        urls: BTreeMap::new(),
        compiled: BTreeMap::new(),
    };
    let err = manifest
        .write_assets_json(Path::new("/nonexistent-insular-dir"))
        .unwrap_err();
    assert!(err.to_string().contains("cannot write assets.json"));
}

fn empty_functions() -> AssetFunctions {
    AssetFunctions::new(
        AssetManifest {
            urls: BTreeMap::new(),
            compiled: BTreeMap::new(),
        },
        UrlStyle::Pretty,
    )
}

#[test]
fn json_call_requires_root_and_reports_missing_or_invalid_data() {
    let functions = empty_functions();
    assert_eq!(
        functions.call("json", &[Value::from("data.json"), Value::from("a")]),
        Some(Value::Null)
    );
    assert_eq!(functions.take_missing(), vec!["json:data.json"]);

    let dir = std::env::temp_dir().join(format!("insular-json-asset-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bad.json"), "{bad").unwrap();
    let functions = empty_functions().with_json_root(&dir);
    assert_eq!(
        functions.call("json", &[Value::from("bad.json")]),
        Some(Value::Null)
    );
    assert_eq!(functions.take_missing(), vec!["json:bad.json"]);
    assert_eq!(
        functions.call("json", &[Value::from("missing.json")]),
        Some(Value::Null)
    );
    assert_eq!(functions.take_missing(), vec!["json:missing.json"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_call_rejects_paths_outside_site_root() {
    let base =
        std::env::temp_dir().join(format!("insular-json-asset-roots-{}", std::process::id()));
    let root = base.join("site");
    std::fs::create_dir_all(&root).unwrap();
    let outside = base.join("outside.json");
    std::fs::write(&outside, r#"{"title":"secret"}"#).unwrap();
    let functions = empty_functions().with_json_root(&root);

    assert_eq!(
        functions.call(
            "json",
            &[Value::from("../outside.json"), Value::from("title")]
        ),
        Some(Value::Null)
    );
    assert_eq!(functions.take_missing(), vec!["json:../outside.json"]);

    let absolute = outside.to_string_lossy().to_string();
    assert_eq!(
        functions.call(
            "json",
            &[Value::Str(absolute.clone().into()), Value::from("title")]
        ),
        Some(Value::Null)
    );
    assert_eq!(functions.take_missing(), vec![format!("json:{absolute}")]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn json_call_reads_nested_values_lists_and_caches() {
    let dir = std::env::temp_dir().join(format!("insular-json-asset-ok-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("site.json"),
        r#"{"title":"Oi","nested":{"n":2},"items":["a","b"]}"#,
    )
    .unwrap();
    let functions = empty_functions().with_json_root(&dir);
    assert_eq!(
        functions.call("json", &[Value::from("./site.json"), Value::from("title")]),
        Some(Value::Str("Oi".into()))
    );
    assert_eq!(
        functions.call("json", &[Value::from("site.json"), Value::from("title")]),
        Some(Value::Str("Oi".into()))
    );
    assert_eq!(
        functions.call("json", &[Value::from("site.json"), Value::from("nested.n")]),
        Some(Value::Int(2))
    );
    assert_eq!(
        functions.call("json", &[Value::from("site.json"), Value::from("items.1")]),
        Some(Value::Str("b".into()))
    );
    assert!(matches!(
        functions.call("json", &[Value::from("site.json")]),
        Some(Value::Map(_))
    ));
    assert_eq!(
        functions.call("json", &[Value::from("site.json"), Value::Int(1)]),
        None
    );
    assert_eq!(
        functions.call("json", &[Value::from("site.json"), Value::from("items.9")]),
        Some(Value::Null)
    );
    assert_eq!(functions.take_missing(), vec!["json:site.json.items.9"]);
    assert_eq!(
        functions.call("json", &[Value::from("site.json"), Value::from("title.x")]),
        Some(Value::Null)
    );
    assert_eq!(functions.take_missing(), vec!["json:site.json.title.x"]);
    let _ = std::fs::remove_dir_all(&dir);
}
