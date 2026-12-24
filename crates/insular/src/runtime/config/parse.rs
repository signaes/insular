use super::sections::{parse_css, parse_design, parse_images, parse_theme};
use super::*;

pub(super) fn parse(source: &str) -> Result<SiteConfig, ConfigError> {
    let value = insular_core::json::decode(source)?;
    let Value::Map(mut map) = value else {
        return Err(ConfigError::NotAnObject);
    };

    let mut config = SiteConfig::default();

    if let Some(value) = map.remove("site") {
        let Value::Map(map) = value else {
            return Err(ConfigError::InvalidValue {
                field: "site".to_string(),
                message: "must be an object".to_string(),
            });
        };
        config.site = Value::Map(map);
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

pub(super) fn parse_bool(value: &Value, field: &str) -> Result<bool, ConfigError> {
    match value {
        Value::Bool(b) => Ok(*b),
        _ => Err(ConfigError::InvalidValue {
            field: field.to_string(),
            message: "must be a boolean".to_string(),
        }),
    }
}
