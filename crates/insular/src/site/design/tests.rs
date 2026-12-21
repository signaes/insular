use super::*;
use std::path::Path;

fn write_temp(name: &str, content: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("insular_design_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("DESIGN.md");
    std::fs::write(&path, content).unwrap();
    (dir, path)
}

#[test]
fn loads_generic_design_md_and_generates_css() {
    let (dir, path) = write_temp(
        "generic",
        "---\ncolors:\n  primary: '#1A1C2E'\n  gray:\n    100: '#f8f9fa'\n    900: '#212529'\ntypography:\n  body-md:\n    fontFamily: 'Public Sans'\n  h1:\n    fontFamily: 'Public Sans'\n    fontSize: 3rem\n    fontWeight: 700\n    lineHeight: 1.1\n    letterSpacing: -0.02em\ncomponents:\n  button-primary:\n    backgroundColor: '{colors.primary}'\n    textColor: '#FFFFFF'\nflags:\n  enabled: true\n---\n# Overview\n",
    );

    let design = DesignSystem::load(&path).unwrap().unwrap();
    assert_eq!(design.path, path);
    assert_eq!(
        design.tokens.get("color-primary").map(String::as_str),
        Some("#1A1C2E")
    );
    assert_eq!(
        design.tokens.get("color-gray-100").map(String::as_str),
        Some("#f8f9fa")
    );
    assert_eq!(
        design.tokens.get("color-gray-900").map(String::as_str),
        Some("#212529")
    );
    assert_eq!(
        design.tokens.get("typography-body-md-font-family"),
        Some(&format_font_family("Public Sans"))
    );
    assert_eq!(
        design
            .tokens
            .get("typography-body-md-font-size")
            .map(String::as_str),
        Some("1rem")
    );
    assert_eq!(
        design
            .tokens
            .get("typography-body-md-font-weight")
            .map(String::as_str),
        Some("400")
    );
    assert_eq!(
        design
            .tokens
            .get("typography-body-md-line-height")
            .map(String::as_str),
        Some("1.5")
    );
    assert_eq!(
        design.tokens.get("typography-body-md-letter-spacing"),
        Some(&"normal".to_string())
    );
    assert_eq!(
        design
            .tokens
            .get("typography-h1-font-size")
            .map(String::as_str),
        Some("3rem")
    );
    assert_eq!(
        design
            .tokens
            .get("typography-h1-font-weight")
            .map(String::as_str),
        Some("700")
    );
    assert_eq!(
        design
            .tokens
            .get("typography-h1-line-height")
            .map(String::as_str),
        Some("1.1")
    );
    assert_eq!(
        design.tokens.get("typography-h1-letter-spacing"),
        Some(&"-0.02em".to_string())
    );
    assert_eq!(
        design
            .tokens
            .get("component-button-primary-background-color"),
        Some(&"{colors.primary}".to_string())
    );
    assert_eq!(
        design.tokens.get("flags-enabled").map(String::as_str),
        Some("true")
    );

    let css = design.to_css();
    assert!(css.contains("  --color-primary: #1A1C2E;"));
    assert!(css.contains("  --color-gray-100: #f8f9fa;"));
    assert!(css.contains("  --component-button-primary-background-color: var(--color-primary);"));
    assert!(css.contains("  --flags-enabled: true;"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_returns_none_for_missing_file() {
    let missing = std::env::temp_dir().join("insular_design_missing_file");
    let _ = std::fs::remove_file(&missing);
    assert!(DesignSystem::load(&missing).unwrap().is_none());
}

#[test]
fn load_reports_io_errors() {
    let dir = std::env::temp_dir().join(format!("insular_design_io_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let err = DesignSystem::load(&dir).unwrap_err();
    assert!(matches!(err, DesignError::Io(_, _)), "{err}");
    assert!(err.to_string().contains("cannot read"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_reports_generic_parse_and_flatten_errors() {
    let cases = [
        (
            "missing",
            "colors:\n  primary: '#fff'\n",
            "must start with frontmatter",
        ),
        (
            "unclosed",
            "---\ncolors:\n  primary: '#fff'\n",
            "not closed",
        ),
        ("yaml", "---\ncolors: [\n---\n", "line "),
        ("sequence", "---\ncolors: []\n---\n", "must be a mapping"),
        (
            "component",
            "---\ncomponents:\n  button: []\n---\n",
            "component entry must be a mapping",
        ),
        (
            "key",
            "---\n1: value\n---\n",
            "token section names must be strings",
        ),
    ];

    for (name, source, expected) in cases {
        let (dir, path) = write_temp(name, source);
        let err = DesignSystem::load(&path).unwrap_err();
        assert!(matches!(err, DesignError::Generic(_, _)), "{name}: {err}");
        let message = err.to_string();
        assert!(message.contains("cannot parse"), "{name}: {message}");
        assert!(message.contains(expected), "{name}: {message}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn to_css_resolves_known_and_keeps_unresolved_references() {
    let mut tokens = std::collections::BTreeMap::new();
    tokens.insert("color-primary".to_string(), "#1A1C2E".to_string());
    tokens.insert(
        "component-button-background-color".to_string(),
        "{colors.primary}".to_string(),
    );
    tokens.insert("broken".to_string(), "{color-primary".to_string());
    tokens.insert(
        "mixed".to_string(),
        "{missing.key} {colors.primary}".to_string(),
    );
    let design = DesignSystem {
        path: std::path::PathBuf::from("DESIGN.md"),
        tokens,
    };
    let css = design.to_css();
    assert!(css.contains("  --color-primary: #1A1C2E;"));
    assert!(css.contains("  --component-button-background-color: var(--color-primary);"));
    assert!(css.contains("  --broken: {color-primary;"));
    assert!(css.contains("  --mixed: {missing.key} var(--color-primary);"));
}

#[test]
fn reexported_helpers_and_error_display_work() {
    let source = "---\ncolors:\n  primary: '#fff'\n---\n# Overview\n";
    let (start, end) = front_matter_range(source).unwrap();
    assert_eq!(&source[start..end], "colors:\n  primary: '#fff'\n");
    assert_eq!(front_matter_range("# no front matter\n"), None);

    assert_eq!(format_font_family("Georgia, serif"), "Georgia, serif");
    assert!(format_font_family("Public Sans").starts_with("Public Sans, system-ui"));
    assert_eq!(format_font_family("   "), format_font_family(""));

    let front_matter = DesignError::FrontMatter("bad".to_string());
    assert_eq!(front_matter.to_string(), "front matter: bad");
    let invalid = DesignError::InvalidToken {
        path: "colors".to_string(),
        message: "bad".to_string(),
    };
    assert_eq!(invalid.to_string(), "invalid token `colors`: bad");
    assert!(std::error::Error::source(&invalid).is_none());
    let _ = Path::new("DESIGN.md");
}
