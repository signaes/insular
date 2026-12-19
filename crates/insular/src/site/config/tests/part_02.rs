use super::*;

#[test]
fn parses_css_config() {
    let config = parse(
        r#"{"css": {"validate": true, "tokens": {"brand": "rebeccapurple", "radius": "0.5rem"}}}"#,
    )
    .unwrap();
    assert!(config.css.validate);
    assert_eq!(
        config.css.tokens.get("brand"),
        Some(&"rebeccapurple".to_string())
    );
    assert_eq!(config.css.tokens.get("radius"), Some(&"0.5rem".to_string()));
}

#[test]
fn css_tokens_must_be_strings() {
    let err = parse(r#"{"css": {"tokens": {"brand": 1}}}"#).unwrap_err();
    assert!(matches!(err, ConfigError::InvalidValue { .. }));
    assert!(err.to_string().contains("css.tokens.brand"));
}

#[test]
fn load_resolves_theme_paths_relative_to_root() {
    let dir = std::env::temp_dir().join("insular-config-theme-test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("insular.json"),
        r#"{"theme": ["themes/primitives.css", "themes/acme.css"]}"#,
    )
    .unwrap();

    let config = load(&dir).unwrap();
    assert_eq!(config.theme.len(), 2);
    assert!(config.theme[0].is_absolute());
    assert!(config.theme[0].starts_with(&dir));

    let _ = std::fs::remove_dir_all(&dir);
}
