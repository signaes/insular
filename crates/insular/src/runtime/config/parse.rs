use super::error::invalid;
use super::load::resolve_alias_path;
use super::sections::{parse_css, parse_design, parse_images, parse_motion, parse_theme};
use super::*;

#[cfg(test)]
pub(super) fn parse(source: &str) -> Result<SiteConfig, ConfigError> {
    parse_with(source, None)
}

pub(super) fn parse_with_root(source: &str, root: &Path) -> Result<SiteConfig, ConfigError> {
    parse_with(source, Some(root))
}

fn parse_with(source: &str, root: Option<&Path>) -> Result<SiteConfig, ConfigError> {
    let value = insular_core::json::decode(source)?;
    let Value::Map(map) = value else {
        return Err(ConfigError::NotAnObject);
    };

    let mut config = SiteConfig::default();
    let mut findings = Vec::new();

    for (key, value) in map {
        match key.as_str() {
            "aliases" => assign(
                &mut config.aliases,
                parse_aliases(&value, root, &mut findings),
            ),
            "css" => assign(&mut config.css, parse_css(&value, &mut findings)),
            "design" => assign(
                &mut config.design,
                parse_design(&value, root, &mut findings),
            ),
            "images" => assign(&mut config.images, parse_images(&value, &mut findings)),
            "layout" => assign(&mut config.layout, parse_layout(&value, &mut findings)),
            "markdown_output" => assign(
                &mut config.markdown_output,
                parse_bool(&value, "markdown_output", &mut findings),
            ),
            "motion" => assign(&mut config.motion, parse_motion(&value, &mut findings)),
            "out" => assign(&mut config.out, parse_out(&value, &mut findings)),
            "prop_check" => assign(
                &mut config.prop_check,
                parse_prop_check(&value, &mut findings),
            ),
            "site" => assign(&mut config.site, parse_site(&value, &mut findings)),
            "theme" => assign(&mut config.theme, parse_theme(&value, root, &mut findings)),
            "url_style" => assign(
                &mut config.url_style,
                parse_url_style(&value, &mut findings),
            ),
            _ => findings.push(ConfigError::UnknownKey(key)),
        }
    }

    if !findings.is_empty() {
        return Err(ConfigError::from_findings(findings));
    }

    if let Some(root) = root {
        config.aliases = config
            .aliases
            .with_components_root(root.join("components"))
            .with_content_root(root.join("content"));
    }

    Ok(config)
}

pub(super) fn assign<T>(target: &mut T, parsed: Option<T>) {
    if let Some(value) = parsed {
        *target = value;
    }
}

fn parse_site(value: &Value, findings: &mut Vec<ConfigError>) -> Option<Value> {
    let Value::Map(map) = value else {
        findings.push(invalid("site", "must be an object"));
        return None;
    };

    Some(Value::Map(map.clone()))
}

fn parse_out(value: &Value, findings: &mut Vec<ConfigError>) -> Option<PathBuf> {
    let Value::Str(path) = value else {
        findings.push(invalid("out", "must be a string"));
        return None;
    };

    if path.is_empty() {
        findings.push(invalid("out", "must not be empty"));
        return None;
    }

    let path = PathBuf::from(path.as_ref());

    if path.is_absolute() {
        findings.push(invalid("out", "must be a relative path"));
        return None;
    }

    if path.components().any(|c| c.as_os_str() == "..") {
        findings.push(invalid("out", "must not contain `..`"));
        return None;
    }

    Some(path)
}

fn parse_layout(value: &Value, findings: &mut Vec<ConfigError>) -> Option<Option<String>> {
    match value {
        Value::Null => Some(None),
        Value::Str(name) => Some(Some(name.to_string())),
        _ => {
            findings.push(invalid("layout", "must be a string or null"));
            None
        }
    }
}

fn parse_url_style(value: &Value, findings: &mut Vec<ConfigError>) -> Option<UrlStyle> {
    let Value::Str(style) = value else {
        findings.push(invalid("url_style", "must be a string"));
        return None;
    };

    match style.as_ref() {
        "pretty" => Some(UrlStyle::Pretty),
        "file" => Some(UrlStyle::File),
        _ => {
            findings.push(invalid("url_style", "must be `pretty` or `file`"));
            None
        }
    }
}

fn parse_prop_check(value: &Value, findings: &mut Vec<ConfigError>) -> Option<PropCheck> {
    let Value::Str(mode) = value else {
        findings.push(invalid("prop_check", "must be a string"));
        return None;
    };

    match mode.as_ref() {
        "strict" => Some(PropCheck::Strict),
        "lenient" => Some(PropCheck::Lenient),
        _ => {
            findings.push(invalid("prop_check", "must be `strict` or `lenient`"));
            None
        }
    }
}

fn parse_aliases(
    value: &Value,
    root: Option<&Path>,
    findings: &mut Vec<ConfigError>,
) -> Option<Aliases> {
    let Value::Map(map) = value else {
        findings.push(invalid("aliases", "must be an object"));
        return None;
    };

    let mut out = Aliases::new();

    for (key, val) in map {
        let key_valid = check_alias_key(key, findings);

        let Value::Str(path) = val else {
            findings.push(invalid(
                "aliases",
                format!("alias `{key}` must map to a string path"),
            ));
            continue;
        };

        if !key_valid {
            continue;
        }

        match resolve_alias_path(root, key, Path::new(path.as_ref())) {
            Ok(resolved) => out.insert(key.clone(), resolved),
            Err(error) => findings.push(error),
        }
    }

    Some(out)
}

fn check_alias_key(key: &str, findings: &mut Vec<ConfigError>) -> bool {
    match validate_tag_name(key) {
        Ok(()) => true,
        Err(message) => {
            findings.push(invalid(
                "aliases",
                format!("invalid alias key `{key}`: {message}"),
            ));
            false
        }
    }
}

pub(super) fn parse_bool(
    value: &Value,
    field: &str,
    findings: &mut Vec<ConfigError>,
) -> Option<bool> {
    match value {
        Value::Bool(b) => Some(*b),
        _ => {
            findings.push(invalid(field, "must be a boolean"));
            None
        }
    }
}
