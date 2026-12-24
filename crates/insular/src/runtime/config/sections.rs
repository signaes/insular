use super::parse::parse_bool;
use super::*;

pub(super) fn parse_theme(value: &Value) -> Result<Vec<PathBuf>, ConfigError> {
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

pub(super) fn parse_images(value: &Value) -> Result<ImageConfig, ConfigError> {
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

pub(super) fn parse_css(value: &Value) -> Result<CssConfig, ConfigError> {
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

pub(super) fn parse_design(value: &Value) -> Result<DesignConfig, ConfigError> {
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

        if !is_supported_image_format(&lower) {
            return Err(ConfigError::InvalidValue {
                field: format!("images.formats[{index}]"),
                message: "must be `webp` or `avif`".to_string(),
            });
        }
        out.push(lower);
    }

    Ok(out)
}

fn is_supported_image_format(format: &str) -> bool {
    format == "webp" || format == "avif"
}
