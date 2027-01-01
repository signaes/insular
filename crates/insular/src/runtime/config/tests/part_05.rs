use super::*;

fn unknown(key: &str) -> ConfigError {
    ConfigError::UnknownKey(key.to_string())
}

fn invalid(field: &str, message: &str) -> ConfigError {
    ConfigError::InvalidValue {
        field: field.to_string(),
        message: message.to_string(),
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("insular-config-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn multiple_findings_are_collected_in_deterministic_key_order() {
    let cases: Vec<(&str, Vec<ConfigError>)> = vec![
        (
            r#"{"zeta": 1, "alpha": 2}"#,
            vec![unknown("alpha"), unknown("zeta")],
        ),
        (
            r#"{"aliases": {"button": "components/button", "x": 1}, "extra": true}"#,
            vec![
                invalid(
                    "aliases",
                    "invalid alias key `button`: `button` collides with a standard HTML element; choose a different name",
                ),
                invalid("aliases", "alias `x` must map to a string path"),
                unknown("extra"),
            ],
        ),
        (
            r#"{"theme": ["themes/a.css", 1, false], "zzz": true}"#,
            vec![
                invalid("theme[1]", "must be a string"),
                invalid("theme[2]", "must be a string"),
                unknown("zzz"),
            ],
        ),
        (
            r#"{
                "zzz": 1,
                "aaa": 2,
                "out": "/absolute",
                "layout": 7,
                "url_style": "directory",
                "prop_check": "loose",
                "markdown_output": "yes",
                "site": [],
                "aliases": {
                    "button": "components/button",
                    "zeta": 5,
                    "bad key": 6
                },
                "theme": ["themes/a.css", 1, false],
                "images": {"widths": [0, 800, -1], "formats": ["jpg", 2, "webp"]},
                "css": {"validate": "yes", "tokens": {"radius": "0.5rem", "brand": 1, "space": []}},
                "design": {"system": 1}
            }"#,
            vec![
                unknown("aaa"),
                invalid(
                    "aliases",
                    "invalid alias key `bad key`: name must not contain whitespace or path separators",
                ),
                invalid("aliases", "alias `bad key` must map to a string path"),
                invalid(
                    "aliases",
                    "invalid alias key `button`: `button` collides with a standard HTML element; choose a different name",
                ),
                invalid("aliases", "alias `zeta` must map to a string path"),
                invalid("css.tokens.brand", "must be a string"),
                invalid("css.tokens.space", "must be a string"),
                invalid("css.validate", "must be a boolean"),
                invalid("design.system", "must be a string"),
                invalid("images.formats[0]", "must be `webp` or `avif`"),
                invalid("images.formats[1]", "must be a string"),
                invalid("images.widths[0]", "must be a positive integer"),
                invalid("images.widths[2]", "must be a positive integer"),
                invalid("layout", "must be a string or null"),
                invalid("markdown_output", "must be a boolean"),
                invalid("out", "must be a relative path"),
                invalid("prop_check", "must be `strict` or `lenient`"),
                invalid("site", "must be an object"),
                invalid("theme[1]", "must be a string"),
                invalid("theme[2]", "must be a string"),
                invalid("url_style", "must be `pretty` or `file`"),
                unknown("zzz"),
            ],
        ),
    ];

    for (source, expected) in cases {
        let error = parse(source).unwrap_err();
        assert_eq!(error.findings(), expected.as_slice(), "source {source}");
        let display = expected
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ");
        assert_eq!(error.to_string(), display, "source {source}");
    }
}

#[test]
fn single_validation_finding_keeps_its_typed_variant() {
    let error = parse(r#"{"unknown": 1}"#).unwrap_err();
    assert_eq!(error, ConfigError::UnknownKey("unknown".to_string()));
    assert_eq!(
        error.findings(),
        &[ConfigError::UnknownKey("unknown".to_string())]
    );

    let not_object = ConfigError::NotAnObject;
    assert_eq!(not_object.findings(), &[ConfigError::NotAnObject]);
}

#[test]
fn unknown_keys_inside_sections_are_ignored() {
    let config =
        parse(r#"{"images": {"extra": 1}, "css": {"extra": 1}, "design": {"extra": 1}, "motion": {"extra": 1}}"#).unwrap();
    assert_eq!(config, SiteConfig::default());
}

#[test]
fn load_collects_every_path_finding_in_deterministic_key_order() {
    let dir = temp_dir("multiple-findings");
    let write = |content: &str| {
        std::fs::write(dir.join("insular.json"), content).unwrap();
    };
    let cases: Vec<(&str, Vec<ConfigError>)> = vec![
        (
            r#"{"aliases": {"z": "/abs", "escape": "../out", "m": "components/ok"}, "theme": ["/abs.css", "../up.css"], "design": {"system": "/abs/DESIGN.md"}}"#,
            vec![
                invalid("aliases", "alias `escape` resolves outside the site root"),
                invalid("aliases", "alias `z` must be a relative path"),
                invalid("design.system", "must be a relative path"),
                invalid("theme[0]", "must be a relative path"),
                invalid("theme[1]", "must not contain `..`"),
            ],
        ),
        (
            r#"{"unknown": true, "out": "/abs", "aliases": {"button": "components/x"}}"#,
            vec![
                invalid(
                    "aliases",
                    "invalid alias key `button`: `button` collides with a standard HTML element; choose a different name",
                ),
                invalid("out", "must be a relative path"),
                unknown("unknown"),
            ],
        ),
    ];

    for (source, expected) in cases {
        write(source);
        let error = load(&dir).unwrap_err();
        assert_eq!(error.findings(), expected.as_slice(), "source {source}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn motion_errors_collect_with_other_findings_in_key_order() {
    let error = parse(r#"{"zzz":1,"motion":{"styles":"other"},"aaa":2}"#).unwrap_err();
    assert_eq!(
        error.findings(),
        &[
            unknown("aaa"),
            invalid("motion.styles", "must be `stylesheet` or `inline`"),
            unknown("zzz"),
        ]
    );
}
