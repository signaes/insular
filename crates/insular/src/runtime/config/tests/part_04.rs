use super::load::normalize_path;
use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("insular-config-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn parse_rejects_wrong_shapes_for_every_section() {
    let cases = vec![
        ("[]", "config must be a JSON object"),
        (r#"{"site": []}"#, "invalid value for `site`"),
        (r#"{"out": 1}"#, "invalid value for `out`: must be a string"),
        (
            r#"{"out": ""}"#,
            "invalid value for `out`: must not be empty",
        ),
        (r#"{"layout": 1}"#, "invalid value for `layout`"),
        (
            r#"{"url_style": 1}"#,
            "invalid value for `url_style`: must be a string",
        ),
        (
            r#"{"prop_check": 1}"#,
            "invalid value for `prop_check`: must be a string",
        ),
        (
            r#"{"prop_check": "other"}"#,
            "must be `strict` or `lenient`",
        ),
        (
            r#"{"aliases": []}"#,
            "invalid value for `aliases`: must be an object",
        ),
        (
            r#"{"aliases": {"x": 1}}"#,
            "alias `x` must map to a string path",
        ),
        (r#"{"images": []}"#, "invalid value for `images`"),
        (r#"{"images": {"widths": 1}}"#, "images.widths`"),
        (r#"{"images": {"formats": 1}}"#, "images.formats`"),
        (r#"{"images": {"formats": [1]}}"#, "images.formats[0]"),
        (r#"{"css": []}"#, "invalid value for `css`"),
        (
            r#"{"css": {"tokens": []}}"#,
            "invalid value for `css.tokens`",
        ),
        (r#"{"design": []}"#, "invalid value for `design`"),
        (
            r#"{"design": {"system": 1}}"#,
            "invalid value for `design.system`",
        ),
    ];

    for (source, expected) in cases {
        let err = parse(source).unwrap_err();
        assert!(
            err.to_string().contains(expected),
            "source {source}: got {err}"
        );
    }
}

#[test]
fn parse_accepts_null_layout_float_widths_and_design_system() {
    let config = parse(
        r#"{"layout": null, "images": {"widths": [1.9, 2]}, "design": {"system": "DESIGN.md"}}"#,
    )
    .unwrap();
    assert_eq!(config.layout, None);
    assert_eq!(config.images.widths, vec![1, 2]);
    assert_eq!(config.design.system, Some(PathBuf::from("DESIGN.md")));
}

#[test]
fn load_rejects_absolute_and_escaping_paths() {
    let dir = temp_dir("reject");
    let write = |content: &str| {
        std::fs::write(dir.join("insular.json"), content).unwrap();
    };

    write(r#"{"aliases": {"x": "/abs/path"}}"#);
    let err = load(&dir).unwrap_err();
    assert!(
        err.to_string()
            .contains("alias `x` must be a relative path")
    );

    write(r#"{"aliases": {"x": "../outside"}}"#);
    let err = load(&dir).unwrap_err();
    assert!(err.to_string().contains("resolves outside the site root"));

    write(r#"{"theme": ["/abs/theme.css"]}"#);
    let err = load(&dir).unwrap_err();
    assert!(err.to_string().contains("theme[0]"));

    write(r#"{"theme": ["../theme.css"]}"#);
    let err = load(&dir).unwrap_err();
    assert!(err.to_string().contains("must not contain `..`"));

    write(r#"{"design": {"system": "/abs/DESIGN.md"}}"#);
    let err = load(&dir).unwrap_err();
    assert!(err.to_string().contains("design.system"));

    write(r#"{"design": {"system": "../DESIGN.md"}}"#);
    let err = load(&dir).unwrap_err();
    assert!(err.to_string().contains("must not contain `..`"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_normalizes_curdir_and_parent_segments() {
    let dir = temp_dir("normalize");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(
        dir.join("insular.json"),
        r#"{"aliases": {"x": "components/../components/card"}, "theme": ["themes/./a.css"]}"#,
    )
    .unwrap();

    let config = load(&dir).unwrap();
    assert_eq!(
        config.aliases.get("x"),
        Some(&dir.join("components").join("card"))
    );
    assert_eq!(config.theme, vec![dir.join("themes").join("a.css")]);

    // A root containing `..` normalizes to outside of itself.
    let unnormalized_root = dir.join("sub").join("..");
    std::fs::write(dir.join("insular.json"), r#"{"theme": ["themes/a.css"]}"#).unwrap();
    let err = load(&unnormalized_root).unwrap_err();
    assert!(err.to_string().contains("resolves outside the site root"));

    std::fs::write(
        dir.join("insular.json"),
        r#"{"design": {"system": "DESIGN.md"}}"#,
    )
    .unwrap();
    let err = load(&unnormalized_root).unwrap_err();
    assert!(err.to_string().contains("resolves outside the site root"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn normalize_path_handles_empty_and_leading_parent_components() {
    assert_eq!(normalize_path(Path::new("")), PathBuf::from("."));
    assert_eq!(normalize_path(Path::new("../x")), PathBuf::from("x"));
    assert_eq!(normalize_path(Path::new("a/../b")), PathBuf::from("b"));
    assert_eq!(normalize_path(Path::new("./a")), PathBuf::from("a"));
}

#[test]
fn parse_design_without_system_leaves_it_unset() {
    let config = parse(r#"{"design": {}}"#).unwrap();
    assert_eq!(config.design.system, None);
}

#[test]
fn load_reports_unreadable_config_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("unreadable");
    let path = dir.join("insular.json");
    std::fs::write(&path, "{}").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let err = load(&dir).unwrap_err();
    assert!(matches!(err, ConfigError::Io(_)), "{err}");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
