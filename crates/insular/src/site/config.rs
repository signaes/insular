//! Site configuration parsed from `insular.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::template::validate_tag_name;
use insular_core::{JsonError, Value};

/// Site-level configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct SiteConfig {
    /// Output directory, relative to the site root.
    pub out: PathBuf,

    /// Default layout name, if any.
    pub layout: Option<String>,

    /// URL mapping style.
    pub url_style: UrlStyle,

    /// Page prop validation mode.
    pub prop_check: PropCheck,

    /// `site` prop injected on every page.
    pub site: Value,

    /// Global component aliases declared in `insular.json`.
    ///
    /// Keys are tag names; values are unresolved component paths relative to
    /// the site root. `load()` resolves these to absolute paths before storing
    /// them in the returned config.
    pub aliases: BTreeMap<String, PathBuf>,

    /// Site theme CSS files declared in `insular.json`.
    ///
    /// Each path is resolved to an absolute path relative to the site root by
    /// `load()`. The files are linked into every rendered page in the order
    /// declared.
    pub theme: Vec<PathBuf>,

    /// Whether to emit a `.md` companion file for every rendered page.
    pub markdown_output: bool,

    /// Image processing configuration.
    pub images: ImageConfig,

    /// CSS processing configuration.
    pub css: CssConfig,

    /// Design-system configuration.
    pub design: DesignConfig,
}

/// Configuration for the `assets/images/` processing pipeline.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageConfig {
    /// Target widths in pixels for generated variants.
    pub widths: Vec<u32>,

    /// Additional output formats to generate besides the default fallback.
    ///
    /// Supported values: `"webp"`, `"avif"`.
    pub formats: Vec<String>,
}

impl Default for ImageConfig {
    fn default() -> Self {
        Self {
            widths: vec![640, 1024, 1600],
            formats: Vec::new(),
        }
    }
}

/// CSS processing configuration.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CssConfig {
    /// When true, `insular check` validates every CSS file the build
    /// touches (theme files and component CSS siblings) and reports
    /// syntax errors as diagnostics.
    pub validate: bool,

    /// Design tokens to expose as CSS custom properties.
    ///
    /// Each key becomes `--<key>` inside a generated `:root` block.
    pub tokens: BTreeMap<String, String>,
}

/// Design-system configuration.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DesignConfig {
    /// Path to a single `DESIGN.md` file.
    ///
    /// If `None`, the build looks for `DESIGN.md` at the site root.
    /// If the file does not exist, no tokens are generated from DESIGN.md.
    pub system: Option<PathBuf>,
}

impl Default for SiteConfig {
    fn default() -> Self {
        Self {
            out: PathBuf::from("dist"),
            layout: None,
            url_style: UrlStyle::Pretty,
            prop_check: PropCheck::Strict,
            site: Value::Map(BTreeMap::new()),
            aliases: BTreeMap::new(),
            theme: Vec::new(),
            markdown_output: false,
            images: ImageConfig::default(),
            css: CssConfig::default(),
            design: DesignConfig::default(),
        }
    }
}

/// URL mapping style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlStyle {
    /// `pages/about.html` → `dist/about/index.html`.
    Pretty,

    /// `pages/about.html` → `dist/about.html`.
    File,
}

/// Page prop validation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropCheck {
    /// Report a diagnostic for every missing page prop.
    Strict,

    /// Silently render missing props as `Null`.
    Lenient,
}

/// An error produced while loading site configuration.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigError {
    /// The config file could not be read.
    Io(String),

    /// JSON parsing failed.
    Json(JsonError),

    /// The top-level JSON value is not an object.
    NotAnObject,

    /// An unknown top-level key was found.
    UnknownKey(String),

    /// A field has an invalid value.
    InvalidValue {
        /// Field name.
        field: String,

        /// Human-readable explanation.
        message: String,
    },
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Io(msg) => write!(f, "cannot read config: {msg}"),
            ConfigError::Json(err) => write!(f, "config JSON error: {err}"),
            ConfigError::NotAnObject => write!(f, "config must be a JSON object"),
            ConfigError::UnknownKey(key) => write!(f, "unknown config key `{key}`"),
            ConfigError::InvalidValue { field, message } => {
                write!(f, "invalid value for `{field}`: {message}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<JsonError> for ConfigError {
    fn from(err: JsonError) -> Self {
        ConfigError::Json(err)
    }
}

/// Load `insular.json` from `root`, applying defaults for missing keys.
pub fn load(root: &Path) -> Result<SiteConfig, ConfigError> {
    let path = root.join("insular.json");

    if !path.exists() {
        return Ok(SiteConfig::default());
    }

    let source = std::fs::read_to_string(&path).map_err(|err| ConfigError::Io(format!("{err}")))?;
    let mut config = parse(&source)?;
    config.aliases = resolve_aliases(root, &config.aliases)?;
    config.theme = resolve_theme_paths(root, &config.theme)?;
    config.design.system = config
        .design
        .system
        .as_ref()
        .map(|path| resolve_design_path(root, path))
        .transpose()?;
    Ok(config)
}

fn resolve_aliases(
    root: &Path,
    aliases: &BTreeMap<String, PathBuf>,
) -> Result<BTreeMap<String, PathBuf>, ConfigError> {
    let mut out = BTreeMap::new();
    for (key, path) in aliases {
        if path.is_absolute() {
            return Err(ConfigError::InvalidValue {
                field: "aliases".to_string(),
                message: format!("alias `{key}` must be a relative path"),
            });
        }
        let resolved = normalize_path(&root.join(path));
        if !resolved.starts_with(root) {
            return Err(ConfigError::InvalidValue {
                field: "aliases".to_string(),
                message: format!("alias `{key}` resolves outside the site root"),
            });
        }
        out.insert(key.clone(), resolved);
    }
    Ok(out)
}

/// Normalize a path by resolving `.` and `..` segments without touching the
/// filesystem.
fn resolve_theme_paths(root: &Path, theme: &[PathBuf]) -> Result<Vec<PathBuf>, ConfigError> {
    let mut out = Vec::with_capacity(theme.len());
    for (index, path) in theme.iter().enumerate() {
        if path.is_absolute() {
            return Err(ConfigError::InvalidValue {
                field: format!("theme[{index}]"),
                message: "must be a relative path".to_string(),
            });
        }
        if path.components().any(|c| c.as_os_str() == "..") {
            return Err(ConfigError::InvalidValue {
                field: format!("theme[{index}]"),
                message: "must not contain `..`".to_string(),
            });
        }
        let resolved = normalize_path(&root.join(path));
        if !resolved.starts_with(root) {
            return Err(ConfigError::InvalidValue {
                field: format!("theme[{index}]"),
                message: format!("`{}` resolves outside the site root", path.display()),
            });
        }
        out.push(resolved);
    }
    Ok(out)
}

fn resolve_design_path(root: &Path, path: &Path) -> Result<PathBuf, ConfigError> {
    if path.is_absolute() {
        return Err(ConfigError::InvalidValue {
            field: "design.system".to_string(),
            message: "must be a relative path".to_string(),
        });
    }
    if path.components().any(|c| c.as_os_str() == "..") {
        return Err(ConfigError::InvalidValue {
            field: "design.system".to_string(),
            message: "must not contain `..`".to_string(),
        });
    }
    let resolved = normalize_path(&root.join(path));
    if !resolved.starts_with(root) {
        return Err(ConfigError::InvalidValue {
            field: "design.system".to_string(),
            message: format!("`{}` resolves outside the site root", path.display()),
        });
    }
    Ok(resolved)
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut stack: Vec<std::ffi::OsString> = Vec::new();

    for component in path.components() {
        match component {
            std::path::Component::Normal(part) => stack.push(part.to_os_string()),
            std::path::Component::ParentDir => {
                if !stack.is_empty() {
                    stack.pop();
                }
            }
            std::path::Component::RootDir => {
                stack.clear();
                stack.push(std::ffi::OsString::from("/"));
            }
            std::path::Component::CurDir => {}
            std::path::Component::Prefix(prefix) => {
                stack.push(prefix.as_os_str().to_os_string());
            }
        }
    }

    if stack.is_empty() {
        PathBuf::from(".")
    } else {
        stack.iter().collect()
    }
}

fn parse(source: &str) -> Result<SiteConfig, ConfigError> {
    let value = insular_core::json::decode(source)?;
    let Value::Map(mut map) = value else {
        return Err(ConfigError::NotAnObject);
    };

    let mut config = SiteConfig::default();

    if let Some(value) = map.remove("site") {
        if matches!(value, Value::Map(_)) {
            config.site = value;
        } else {
            return Err(ConfigError::InvalidValue {
                field: "site".to_string(),
                message: "must be an object".to_string(),
            });
        }
    }

    if let Some(value) = map.remove("out") {
        config.out = parse_out(&value)?;
    }

    if let Some(value) = map.remove("layout") {
        config.layout = parse_layout(&value)?;
    }

    if let Some(value) = map.remove("url_style") {
        config.url_style = parse_url_style(&value)?;
    }

    if let Some(value) = map.remove("prop_check") {
        config.prop_check = parse_prop_check(&value)?;
    }

    if let Some(value) = map.remove("aliases") {
        config.aliases = parse_aliases(&value)?;
    }

    if let Some(value) = map.remove("theme") {
        config.theme = parse_theme(&value)?;
    }

    if let Some(value) = map.remove("markdown_output") {
        config.markdown_output = parse_bool(&value, "markdown_output")?;
    }

    if let Some(value) = map.remove("images") {
        config.images = parse_images(&value)?;
    }

    if let Some(value) = map.remove("css") {
        config.css = parse_css(&value)?;
    }

    if let Some(value) = map.remove("design") {
        config.design = parse_design(&value)?;
    }

    if let Some((key, _)) = map.iter().next() {
        return Err(ConfigError::UnknownKey(key.clone()));
    }

    Ok(config)
}

fn parse_out(value: &Value) -> Result<PathBuf, ConfigError> {
    let Value::Str(path) = value else {
        return Err(ConfigError::InvalidValue {
            field: "out".to_string(),
            message: "must be a string".to_string(),
        });
    };

    if path.is_empty() {
        return Err(ConfigError::InvalidValue {
            field: "out".to_string(),
            message: "must not be empty".to_string(),
        });
    }

    let path = PathBuf::from(path.as_ref());

    if path.is_absolute() {
        return Err(ConfigError::InvalidValue {
            field: "out".to_string(),
            message: "must be a relative path".to_string(),
        });
    }

    if path.components().any(|c| c.as_os_str() == "..") {
        return Err(ConfigError::InvalidValue {
            field: "out".to_string(),
            message: "must not contain `..`".to_string(),
        });
    }

    Ok(path)
}

fn parse_layout(value: &Value) -> Result<Option<String>, ConfigError> {
    match value {
        Value::Null => Ok(None),
        Value::Str(name) => Ok(Some(name.to_string())),
        _ => Err(ConfigError::InvalidValue {
            field: "layout".to_string(),
            message: "must be a string or null".to_string(),
        }),
    }
}

fn parse_url_style(value: &Value) -> Result<UrlStyle, ConfigError> {
    let Value::Str(style) = value else {
        return Err(ConfigError::InvalidValue {
            field: "url_style".to_string(),
            message: "must be a string".to_string(),
        });
    };

    match style.as_ref() {
        "pretty" => Ok(UrlStyle::Pretty),
        "file" => Ok(UrlStyle::File),
        _ => Err(ConfigError::InvalidValue {
            field: "url_style".to_string(),
            message: "must be `pretty` or `file`".to_string(),
        }),
    }
}

fn parse_prop_check(value: &Value) -> Result<PropCheck, ConfigError> {
    let Value::Str(mode) = value else {
        return Err(ConfigError::InvalidValue {
            field: "prop_check".to_string(),
            message: "must be a string".to_string(),
        });
    };

    match mode.as_ref() {
        "strict" => Ok(PropCheck::Strict),
        "lenient" => Ok(PropCheck::Lenient),
        _ => Err(ConfigError::InvalidValue {
            field: "prop_check".to_string(),
            message: "must be `strict` or `lenient`".to_string(),
        }),
    }
}

fn parse_aliases(value: &Value) -> Result<BTreeMap<String, PathBuf>, ConfigError> {
    let Value::Map(map) = value else {
        return Err(ConfigError::InvalidValue {
            field: "aliases".to_string(),
            message: "must be an object".to_string(),
        });
    };

    let mut out = BTreeMap::new();
    for (key, val) in map {
        if let Err(message) = validate_tag_name(key) {
            return Err(ConfigError::InvalidValue {
                field: "aliases".to_string(),
                message: format!("invalid alias key `{key}`: {message}"),
            });
        }
        let Value::Str(path) = val else {
            return Err(ConfigError::InvalidValue {
                field: "aliases".to_string(),
                message: format!("alias `{key}` must map to a string path"),
            });
        };
        out.insert(key.clone(), PathBuf::from(path.as_ref()));
    }
    Ok(out)
}

fn parse_bool(value: &Value, field: &str) -> Result<bool, ConfigError> {
    match value {
        Value::Bool(b) => Ok(*b),
        _ => Err(ConfigError::InvalidValue {
            field: field.to_string(),
            message: "must be a boolean".to_string(),
        }),
    }
}

fn parse_theme(value: &Value) -> Result<Vec<PathBuf>, ConfigError> {
    let Value::List(list) = value else {
        return Err(ConfigError::InvalidValue {
            field: "theme".to_string(),
            message: "must be an array".to_string(),
        });
    };

    let mut out = Vec::with_capacity(list.len());
    for (index, item) in list.iter().enumerate() {
        let Value::Str(path) = item else {
            return Err(ConfigError::InvalidValue {
                field: format!("theme[{index}]"),
                message: "must be a string".to_string(),
            });
        };
        out.push(PathBuf::from(path.as_ref()));
    }
    Ok(out)
}

fn parse_images(value: &Value) -> Result<ImageConfig, ConfigError> {
    let Value::Map(map) = value else {
        return Err(ConfigError::InvalidValue {
            field: "images".to_string(),
            message: "must be an object".to_string(),
        });
    };

    let mut config = ImageConfig::default();

    if let Some(value) = map.get("widths") {
        config.widths = parse_image_widths(value)?;
    }

    if let Some(value) = map.get("formats") {
        config.formats = parse_image_formats(value)?;
    }

    Ok(config)
}

fn parse_css(value: &Value) -> Result<CssConfig, ConfigError> {
    let Value::Map(map) = value else {
        return Err(ConfigError::InvalidValue {
            field: "css".to_string(),
            message: "must be an object".to_string(),
        });
    };

    let mut config = CssConfig::default();

    if let Some(value) = map.get("validate") {
        config.validate = parse_bool(value, "css.validate")?;
    }

    if let Some(value) = map.get("tokens") {
        config.tokens = parse_css_tokens(value)?;
    }

    Ok(config)
}

fn parse_css_tokens(value: &Value) -> Result<BTreeMap<String, String>, ConfigError> {
    let Value::Map(map) = value else {
        return Err(ConfigError::InvalidValue {
            field: "css.tokens".to_string(),
            message: "must be an object".to_string(),
        });
    };

    let mut out = BTreeMap::new();
    for (key, val) in map {
        let Value::Str(value) = val else {
            return Err(ConfigError::InvalidValue {
                field: format!("css.tokens.{key}"),
                message: "must be a string".to_string(),
            });
        };
        out.insert(key.clone(), value.to_string());
    }
    Ok(out)
}

fn parse_design(value: &Value) -> Result<DesignConfig, ConfigError> {
    let Value::Map(map) = value else {
        return Err(ConfigError::InvalidValue {
            field: "design".to_string(),
            message: "must be an object".to_string(),
        });
    };

    let mut config = DesignConfig::default();

    if let Some(value) = map.get("system") {
        let Value::Str(path) = value else {
            return Err(ConfigError::InvalidValue {
                field: "design.system".to_string(),
                message: "must be a string".to_string(),
            });
        };
        config.system = Some(PathBuf::from(path.as_ref()));
    }

    Ok(config)
}

fn parse_image_widths(value: &Value) -> Result<Vec<u32>, ConfigError> {
    let Value::List(list) = value else {
        return Err(ConfigError::InvalidValue {
            field: "images.widths".to_string(),
            message: "must be an array of positive integers".to_string(),
        });
    };

    let mut out = Vec::with_capacity(list.len());
    for (index, item) in list.iter().enumerate() {
        let width = match item {
            Value::Int(n) if *n > 0 => *n as u32,
            Value::Float(f) if *f > 0.0 => *f as u32,
            _ => {
                return Err(ConfigError::InvalidValue {
                    field: format!("images.widths[{index}]"),
                    message: "must be a positive integer".to_string(),
                });
            }
        };
        out.push(width);
    }

    Ok(out)
}

fn parse_image_formats(value: &Value) -> Result<Vec<String>, ConfigError> {
    let Value::List(list) = value else {
        return Err(ConfigError::InvalidValue {
            field: "images.formats".to_string(),
            message: "must be an array of strings".to_string(),
        });
    };

    let mut out = Vec::with_capacity(list.len());
    for (index, item) in list.iter().enumerate() {
        let Value::Str(name) = item else {
            return Err(ConfigError::InvalidValue {
                field: format!("images.formats[{index}]"),
                message: "must be a string".to_string(),
            });
        };
        let lower = name.to_ascii_lowercase();
        if lower != "webp" && lower != "avif" {
            return Err(ConfigError::InvalidValue {
                field: format!("images.formats[{index}]"),
                message: "must be `webp` or `avif`".to_string(),
            });
        }
        out.push(lower);
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_config_uses_defaults() {
        let config = load(Path::new("/nonexistent")).unwrap();
        assert_eq!(config, SiteConfig::default());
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
        assert!(config.aliases["shadcn-button"].is_absolute());
        assert!(config.aliases["shadcn-button"].starts_with(&dir));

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
}
