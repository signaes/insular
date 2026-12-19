use super::names::{
    as_string_key, camel_to_kebab, default_font_family, format_font_family, scalar_key,
    singularize, value_to_string,
};
use super::*;

/// Flatten the parsed YAML into dotted token keys and raw values.
pub(super) fn flatten_tokens(
    value: &serde_yaml::Value,
) -> Result<BTreeMap<String, String>, DesignError> {
    let mut out = BTreeMap::new();
    let Value::Mapping(map) = value else {
        return Err(DesignError::FrontMatter(
            "DESIGN.md front matter must be a YAML mapping".to_string(),
        ));
    };

    for (key, val) in map {
        let section = as_string_key(key)?;

        match section.as_str() {
            "typography" => flatten_typography(val, &mut out)?,
            "components" => flatten_components(val, &mut out)?,
            _ => flatten_scalar_section(&section, val, &mut out)?,
        }
    }

    Ok(out)
}

/// Flatten a section whose values are scalars (or nested mappings of scalars).
///
/// Section names are singularized so `colors: { primary: ... }` becomes
/// `color-primary` rather than `colors-primary`.
fn flatten_scalar_section(
    section: &str,
    value: &serde_yaml::Value,
    out: &mut BTreeMap<String, String>,
) -> Result<(), DesignError> {
    let Value::Mapping(map) = value else {
        return Err(DesignError::InvalidToken {
            path: section.to_string(),
            message: "must be a mapping".to_string(),
        });
    };

    let section = singularize(section);

    for (key, val) in map {
        let name = scalar_key(key)?;
        flatten_scalar_value(&format!("{section}-{name}"), val, out)?;
    }
    Ok(())
}

fn flatten_scalar_value(
    path: &str,
    value: &serde_yaml::Value,
    out: &mut BTreeMap<String, String>,
) -> Result<(), DesignError> {
    match value {
        Value::String(_) | Value::Number(_) | Value::Bool(_) => {
            out.insert(path.to_string(), value_to_string(value));
            Ok(())
        }
        Value::Mapping(map) => {
            for (key, val) in map {
                let name = scalar_key(key)?;
                flatten_scalar_value(&format!("{path}-{name}"), val, out)?;
            }
            Ok(())
        }
        _ => Err(DesignError::InvalidToken {
            path: path.to_string(),
            message: "token value must be a scalar or nested mapping".to_string(),
        }),
    }
}

/// Flatten the `typography` section.
///
/// Each entry is an object with optional `fontFamily`, `fontSize`,
/// `fontWeight`, `lineHeight`, and `letterSpacing` fields.
fn flatten_typography(
    value: &serde_yaml::Value,
    out: &mut BTreeMap<String, String>,
) -> Result<(), DesignError> {
    let Value::Mapping(map) = value else {
        return Err(DesignError::InvalidToken {
            path: "typography".to_string(),
            message: "must be a mapping".to_string(),
        });
    };

    for (key, val) in map {
        let name = scalar_key(key)?;
        let path = format!("typography-{name}");
        let Value::Mapping(fields) = val else {
            return Err(DesignError::InvalidToken {
                path: path.clone(),
                message: "typography entry must be a mapping".to_string(),
            });
        };

        let mut used = BTreeMap::new();

        for (field_key, field_val) in fields {
            let field = scalar_key(field_key)?;
            used.insert(field.clone(), field_val.clone());
        }

        let font_family = used
            .get("fontFamily")
            .map(|v| format_font_family(&value_to_string(v)))
            .unwrap_or_else(default_font_family);
        let font_size = used
            .get("fontSize")
            .map(value_to_string)
            .unwrap_or_else(|| "1rem".to_string());
        let font_weight = used
            .get("fontWeight")
            .map(value_to_string)
            .unwrap_or_else(|| "400".to_string());
        let line_height = used
            .get("lineHeight")
            .map(value_to_string)
            .unwrap_or_else(|| "1.5".to_string());
        let letter_spacing = used
            .get("letterSpacing")
            .map(value_to_string)
            .unwrap_or_else(|| "normal".to_string());

        out.insert(format!("{path}-font-family"), font_family);
        out.insert(format!("{path}-font-size"), font_size);
        out.insert(format!("{path}-font-weight"), font_weight);
        out.insert(format!("{path}-line-height"), line_height);
        out.insert(format!("{path}-letter-spacing"), letter_spacing);
    }

    Ok(())
}

/// Flatten the `components` section.
///
/// Each entry is an object of token properties. Property keys are converted
/// from camelCase to kebab-case.
fn flatten_components(
    value: &serde_yaml::Value,
    out: &mut BTreeMap<String, String>,
) -> Result<(), DesignError> {
    let Value::Mapping(map) = value else {
        return Err(DesignError::InvalidToken {
            path: "components".to_string(),
            message: "must be a mapping".to_string(),
        });
    };

    for (key, val) in map {
        let name = scalar_key(key)?;
        let path = format!("component-{name}");
        let Value::Mapping(props) = val else {
            return Err(DesignError::InvalidToken {
                path: path.clone(),
                message: "component entry must be a mapping".to_string(),
            });
        };

        for (prop_key, prop_val) in props {
            let prop = scalar_key(prop_key)?;
            let prop_kebab = camel_to_kebab(&prop);
            let value = match prop_val {
                Value::String(_) | Value::Number(_) | Value::Bool(_) => value_to_string(prop_val),
                _ => {
                    return Err(DesignError::InvalidToken {
                        path: format!("{path}-{prop}"),
                        message: "component token value must be a scalar".to_string(),
                    });
                }
            };
            out.insert(format!("{path}-{prop_kebab}"), value);
        }
    }

    Ok(())
}
