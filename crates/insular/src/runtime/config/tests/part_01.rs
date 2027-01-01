use super::*;

#[test]
fn missing_config_uses_defaults() {
    let config = load(Path::new("/nonexistent")).unwrap();
    let expected = SiteConfig {
        aliases: Aliases::new()
            .with_components_root(PathBuf::from("/nonexistent/components"))
            .with_content_root(PathBuf::from("/nonexistent/content")),
        ..SiteConfig::default()
    };
    assert_eq!(config, expected);
    assert_eq!(
        config.aliases.content_root(),
        Some(Path::new("/nonexistent/content"))
    );
}

#[test]
fn parses_full_config() {
    let source = r#"{
            "site": { "title": "Example" },
            "out": "build",
            "layout": "base",
            "url_style": "file",
            "prop_check": "lenient"
        }"#;

    let config = parse(source).unwrap();
    assert_eq!(config.out, PathBuf::from("build"));
    assert_eq!(config.layout, Some("base".to_string()));
    assert_eq!(config.url_style, UrlStyle::File);
    assert_eq!(config.prop_check, PropCheck::Lenient);
    assert!(matches!(config.site, Value::Map(_)));
}

#[test]
fn unknown_key_is_an_error() {
    let err = parse(r#"{"unknown": 1}"#).unwrap_err();
    assert!(matches!(err, ConfigError::UnknownKey(_)));
}

#[test]
fn invalid_url_style_is_an_error() {
    let err = parse(r#"{"url_style": "directory"}"#).unwrap_err();
    assert!(matches!(err, ConfigError::InvalidValue { .. }));
}

#[test]
fn out_must_be_relative() {
    let err = parse(r#"{"out": "/absolute"}"#).unwrap_err();
    assert!(matches!(err, ConfigError::InvalidValue { .. }));
}

#[test]
fn out_must_not_contain_parent() {
    let err = parse(r#"{"out": "../build"}"#).unwrap_err();
    assert!(matches!(err, ConfigError::InvalidValue { .. }));
}

#[test]
fn parses_aliases() {
    let source = r#"{"aliases": {"shadcn-button": "components/shadcn/button"}}"#;
    let config = parse(source).unwrap();
    assert_eq!(
        config.aliases.get("shadcn-button"),
        Some(&PathBuf::from("components/shadcn/button"))
    );
}

#[test]
fn rejects_html_element_alias_key() {
    let err = parse(r#"{"aliases": {"button": "components/shadcn/button"}}"#).unwrap_err();
    assert!(matches!(err, ConfigError::InvalidValue { .. }));
    assert!(err.to_string().contains("standard HTML element"));
}

#[test]
fn load_resolves_alias_paths_relative_to_root() {
    let dir = std::env::temp_dir().join("insular-config-alias-test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("insular.json"),
        r#"{"aliases": {"shadcn-button": "components/shadcn/button"}}"#,
    )
    .unwrap();

    let config = load(&dir).unwrap();
    let alias = config.aliases.get("shadcn-button").unwrap();
    assert!(alias.is_absolute());
    assert!(alias.starts_with(&dir));
    assert_eq!(
        config.aliases.content_root(),
        Some(dir.join("content").as_path())
    );
    assert_eq!(
        config.aliases.components_root(),
        Some(dir.join("components").as_path())
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parses_theme_array() {
    let config = parse(r#"{"theme": ["themes/primitives.css", "themes/acme.css"]}"#).unwrap();
    assert_eq!(
        config.theme,
        vec![
            PathBuf::from("themes/primitives.css"),
            PathBuf::from("themes/acme.css"),
        ]
    );
}

#[test]
fn theme_must_be_an_array() {
    let err = parse(r#"{"theme": "themes/acme.css"}"#).unwrap_err();
    assert!(matches!(err, ConfigError::InvalidValue { .. }));
    assert!(err.to_string().contains("must be an array"));
}

#[test]
fn theme_entries_must_be_strings() {
    let err = parse(r#"{"theme": ["themes/a.css", 1]}"#).unwrap_err();
    assert!(matches!(err, ConfigError::InvalidValue { .. }));
    assert!(err.to_string().contains("theme[1]"));
}

#[test]
fn parses_markdown_output() {
    let config = parse(r#"{"markdown_output": true}"#).unwrap();
    assert!(config.markdown_output);
}

#[test]
fn markdown_output_must_be_boolean() {
    let err = parse(r#"{"markdown_output": "yes"}"#).unwrap_err();
    assert!(matches!(err, ConfigError::InvalidValue { .. }));
    assert!(err.to_string().contains("must be a boolean"));
}

#[test]
fn default_image_config() {
    let config = SiteConfig::default();
    assert_eq!(config.images.widths, vec![640, 1024, 1600]);
    assert!(config.images.formats.is_empty());
}

#[test]
fn parses_image_config() {
    let config =
        parse(r#"{"images": {"widths": [400, 800], "formats": ["webp", "avif"]}}"#).unwrap();
    assert_eq!(config.images.widths, vec![400, 800]);
    assert_eq!(config.images.formats, vec!["webp", "avif"]);
}

#[test]
fn image_widths_must_be_positive() {
    let err = parse(r#"{"images": {"widths": [0]}}"#).unwrap_err();
    assert!(matches!(err, ConfigError::InvalidValue { .. }));
    assert!(err.to_string().contains("images.widths[0]"));
}

#[test]
fn image_formats_must_be_webp_or_avif() {
    let err = parse(r#"{"images": {"formats": ["jpg"]}}"#).unwrap_err();
    assert!(matches!(err, ConfigError::InvalidValue { .. }));
    assert!(err.to_string().contains("images.formats[0]"));
}

#[test]
fn image_config_preserves_partial_keys() {
    let config = parse(r#"{"images": {"formats": ["webp"]}}"#).unwrap();
    assert_eq!(config.images.widths, vec![640, 1024, 1600]);
    assert_eq!(config.images.formats, vec!["webp"]);
}

#[test]
fn motion_styles_default_to_stylesheet_and_parse_inline() {
    let default = SiteConfig::default();
    assert_eq!(default.motion.styles, MotionStyleMode::Stylesheet);
    assert_eq!(
        parse("{}").unwrap().motion.styles,
        MotionStyleMode::Stylesheet
    );
    assert_eq!(
        parse(r#"{"motion":{"styles":"stylesheet"}}"#)
            .unwrap()
            .motion
            .styles,
        MotionStyleMode::Stylesheet
    );
    assert_eq!(
        parse(r#"{"motion":{"styles":"inline"}}"#)
            .unwrap()
            .motion
            .styles,
        MotionStyleMode::Inline
    );
}

#[test]
fn invalid_motion_config_names_the_key() {
    let cases = [
        (
            r#"{"motion":[]}"#,
            "invalid value for `motion`: must be an object",
        ),
        (
            r#"{"motion":{"styles":1}}"#,
            "invalid value for `motion.styles`: must be a string",
        ),
        (
            r#"{"motion":{"styles":"external"}}"#,
            "invalid value for `motion.styles`: must be `stylesheet` or `inline`",
        ),
    ];

    for (source, expected) in cases {
        let err = parse(source).unwrap_err();
        assert!(matches!(err, ConfigError::InvalidValue { .. }), "{source}");
        assert!(err.to_string().contains(expected), "{source}: {err}");
    }
}
