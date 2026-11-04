//! Site configuration parsed from `insular.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
}

impl Default for SiteConfig {
    fn default() -> Self {
        Self {
            out: PathBuf::from("dist"),
            layout: None,
            url_style: UrlStyle::Pretty,
            prop_check: PropCheck::Strict,
            site: Value::Map(BTreeMap::new()),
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
    parse(&source)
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
}
