use super::flatten::flatten_tokens;
use super::frontmatter::extract_front_matter;
use super::names::camel_to_kebab;
use super::system::resolve_references;
use super::*;

#[test]
fn extracts_front_matter() {
    let source = "---\ncolors:\n  primary: '#fff'\n---\n# Overview\n";
    assert_eq!(
        extract_front_matter(source).unwrap().trim(),
        "colors:\n  primary: '#fff'"
    );
}

#[test]
fn rejects_missing_opening_delimiter() {
    let source = "colors:\n  primary: '#fff'\n---\n";
    assert!(extract_front_matter(source).is_err());
}

#[test]
fn rejects_unclosed_front_matter() {
    let source = "---\ncolors:\n  primary: '#fff'\n";
    assert!(extract_front_matter(source).is_err());
}

#[test]
fn flattens_scalar_section() {
    let yaml: serde_yaml::Value =
        serde_yaml::from_str("colors:\n  primary: '#1A1C2E'\n  secondary: '#6C7278'\n").unwrap();
    let tokens = flatten_tokens(&yaml).unwrap();
    assert_eq!(tokens.get("color-primary"), Some(&"#1A1C2E".to_string()));
    assert_eq!(tokens.get("color-secondary"), Some(&"#6C7278".to_string()));
}

#[test]
fn flattens_nested_scalar_section() {
    let yaml: serde_yaml::Value =
        serde_yaml::from_str("colors:\n  gray:\n    100: '#f8f9fa'\n    900: '#212529'\n").unwrap();
    let tokens = flatten_tokens(&yaml).unwrap();
    assert_eq!(tokens.get("color-gray-100"), Some(&"#f8f9fa".to_string()));
    assert_eq!(tokens.get("color-gray-900"), Some(&"#212529".to_string()));
}

#[test]
fn typography_uses_defaults() {
    let yaml: serde_yaml::Value =
        serde_yaml::from_str("typography:\n  body-md:\n    fontFamily: 'Public Sans'\n").unwrap();
    let tokens = flatten_tokens(&yaml).unwrap();
    assert_eq!(
        tokens.get("typography-body-md-font-family"),
        Some(&format_font_family("Public Sans"))
    );
    assert_eq!(
        tokens.get("typography-body-md-font-size"),
        Some(&"1rem".to_string())
    );
    assert_eq!(
        tokens.get("typography-body-md-font-weight"),
        Some(&"400".to_string())
    );
    assert_eq!(
        tokens.get("typography-body-md-line-height"),
        Some(&"1.5".to_string())
    );
    assert_eq!(
        tokens.get("typography-body-md-letter-spacing"),
        Some(&"normal".to_string())
    );
}

#[test]
fn typography_respects_provided_values() {
    let yaml: serde_yaml::Value = serde_yaml::from_str(
        "typography:\n  h1:\n    fontFamily: 'Public Sans'\n    fontSize: 3rem\n    fontWeight: 700\n    lineHeight: 1.1\n    letterSpacing: -0.02em\n",
    )
    .unwrap();
    let tokens = flatten_tokens(&yaml).unwrap();
    assert_eq!(
        tokens.get("typography-h1-font-size"),
        Some(&"3rem".to_string())
    );
    assert_eq!(
        tokens.get("typography-h1-font-weight"),
        Some(&"700".to_string())
    );
    assert_eq!(
        tokens.get("typography-h1-line-height"),
        Some(&"1.1".to_string())
    );
    assert_eq!(
        tokens.get("typography-h1-letter-spacing"),
        Some(&"-0.02em".to_string())
    );
}

#[test]
fn font_family_does_not_duplicate_generic() {
    assert_eq!(format_font_family("Georgia, serif"), "Georgia, serif");
    assert_eq!(format_font_family("system-ui"), "system-ui");
}

#[test]
fn components_flatten_to_kebab_properties() {
    let yaml: serde_yaml::Value = serde_yaml::from_str(
        "components:\n  button-primary:\n    backgroundColor: '{colors.primary}'\n    textColor: '#FFFFFF'\n",
    )
    .unwrap();
    let tokens = flatten_tokens(&yaml).unwrap();
    assert_eq!(
        tokens.get("component-button-primary-background-color"),
        Some(&"{colors.primary}".to_string())
    );
    assert_eq!(
        tokens.get("component-button-primary-text-color"),
        Some(&"#FFFFFF".to_string())
    );
}

#[test]
fn resolves_token_references() {
    let mut tokens = BTreeMap::new();
    tokens.insert("color-primary".to_string(), "#1A1C2E".to_string());
    tokens.insert(
        "component-button-primary-background-color".to_string(),
        "{colors.primary}".to_string(),
    );
    let resolved = resolve_references(&tokens);
    assert_eq!(
        resolved.get("component-button-primary-background-color"),
        Some(&"var(--color-primary)".to_string())
    );
}

#[test]
fn generates_css_output() {
    let design = DesignSystem {
        path: PathBuf::from("DESIGN.md"),
        tokens: {
            let mut m = BTreeMap::new();
            m.insert("color-primary".to_string(), "#1A1C2E".to_string());
            m.insert("spacing-md".to_string(), "1rem".to_string());
            m
        },
    };
    let css = design.to_css();
    assert!(css.contains("--color-primary: #1A1C2E;"));
    assert!(css.contains("--spacing-md: 1rem;"));
}

#[test]
fn camel_to_kebab_converts() {
    assert_eq!(camel_to_kebab("backgroundColor"), "background-color");
    assert_eq!(camel_to_kebab("borderRadius"), "border-radius");
    assert_eq!(camel_to_kebab("already-kebab"), "already-kebab");
}

#[test]
fn flatten_rejects_bad_section_and_entry_shapes() {
    let cases = [
        ("not-a-map", "front matter must be a YAML mapping"),
        ("colors: []\n", "`colors`: must be a mapping"),
        (
            "colors:\n  primary: [1, 2]\n",
            "token value must be a scalar or nested mapping",
        ),
        ("typography: []\n", "invalid token `typography`"),
        ("components: []\n", "invalid token `components`"),
        (
            "components:\n  button: []\n",
            "component entry must be a mapping",
        ),
        (
            "components:\n  button:\n    icon: [1]\n",
            "component token value must be a scalar",
        ),
        ("1: value\n", "token section names must be strings"),
        (
            "colors:\n  true: '#fff'\n",
            "token keys must be strings or numbers",
        ),
    ];
    for (source, expected) in cases {
        let yaml: serde_yaml::Value = serde_yaml::from_str(source).unwrap();
        let err = flatten_tokens(&yaml).unwrap_err();
        assert!(err.to_string().contains(expected), "{source}: {err}");
    }
}

#[test]
fn flatten_handles_bool_null_sequence_and_all_section_names() {
    let yaml: serde_yaml::Value = serde_yaml::from_str(
        "shadows:\n  sm: 1px\nspaces:\n  md: 1rem\nsizes:\n  lg: 2rem\nfonts:\n  sans: Inter\nflags:\n  enabled: true\nradii:\n  sm: 2px\ntypography:\n  body:\n    fontWeight: true\n    fontSize: null\n    fontFamily: [a, b]\n",
    )
    .unwrap();
    let tokens = flatten_tokens(&yaml).unwrap();
    assert_eq!(tokens.get("shadow-sm"), Some(&"1px".to_string()));
    assert_eq!(tokens.get("space-md"), Some(&"1rem".to_string()));
    assert_eq!(tokens.get("size-lg"), Some(&"2rem".to_string()));
    assert_eq!(tokens.get("font-sans"), Some(&"Inter".to_string()));
    assert_eq!(tokens.get("flags-enabled"), Some(&"true".to_string()));
    assert_eq!(tokens.get("radii-sm"), Some(&"2px".to_string()));
    assert_eq!(
        tokens.get("typography-body-font-weight"),
        Some(&"true".to_string())
    );
    assert_eq!(
        tokens.get("typography-body-font-size"),
        Some(&"null".to_string())
    );
    assert!(tokens.contains_key("typography-body-font-family"));
}

#[test]
fn design_names_cover_empty_font_and_singularize_variants() {
    assert_eq!(
        format_font_family("   "),
        super::names::default_font_family()
    );
    assert_eq!(super::names::singularize("components"), "component");
    assert_eq!(super::names::singularize("colors"), "color");
    assert_eq!(super::names::singularize("other"), "other");
}

#[test]
fn design_error_displays_and_unresolved_references() {
    let io = DesignError::Io(
        PathBuf::from("DESIGN.md"),
        std::io::Error::new(std::io::ErrorKind::NotFound, "missing"),
    );
    assert!(io.to_string().contains("cannot read DESIGN.md"));

    let yaml_err = serde_yaml::from_str::<serde_yaml::Value>("[").unwrap_err();
    let yaml = DesignError::Yaml(PathBuf::from("DESIGN.md"), yaml_err);
    assert!(yaml.to_string().contains("cannot parse YAML in DESIGN.md"));

    let fm = DesignError::FrontMatter("bad".to_string());
    assert_eq!(fm.to_string(), "front matter: bad");

    let mut tokens = BTreeMap::new();
    tokens.insert("color-primary".to_string(), "#fff".to_string());
    tokens.insert("broken".to_string(), "{color-primary".to_string());
    tokens.insert(
        "mixed".to_string(),
        "{missing.key} {colors.primary}".to_string(),
    );
    let resolved = resolve_references(&tokens);
    assert_eq!(resolved.get("broken"), Some(&"{color-primary".to_string()));
    assert_eq!(
        resolved.get("mixed"),
        Some(&"{missing.key} var(--color-primary)".to_string())
    );
}

#[test]
fn design_system_load_reports_io_and_yaml_errors() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("insular-design-load-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let path = dir.join("DESIGN.md");
    std::fs::write(&path, "---\ncolors: []\n---\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let err = DesignSystem::load(&path).unwrap_err();
    assert!(matches!(err, DesignError::Io(_, _)), "{err}");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();

    std::fs::write(&path, "---\ncolors: [\n---\n").unwrap();
    let err = DesignSystem::load(&path).unwrap_err();
    assert!(matches!(err, DesignError::Yaml(_, _)), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}
