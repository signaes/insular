use super::error::invalid;
use super::load::{resolve_design_path, resolve_theme_path};
use super::parse::{assign, parse_bool};
use super::*;

pub(super) fn parse_theme(
    value: &Value,
    root: Option<&Path>,
    findings: &mut Vec<ConfigError>,
) -> Option<Vec<PathBuf>> {
    let Value::List(list) = value else {
        findings.push(invalid("theme", "must be an array"));
        return None;
    };

    let mut out = Vec::with_capacity(list.len());

    for (index, item) in list.iter().enumerate() {
        let Value::Str(path) = item else {
            findings.push(invalid(format!("theme[{index}]"), "must be a string"));
            continue;
        };

        match resolve_theme_path(root, index, Path::new(path.as_ref())) {
            Ok(resolved) => out.push(resolved),
            Err(error) => findings.push(error),
        }
    }

    Some(out)
}

pub(super) fn parse_images(value: &Value, findings: &mut Vec<ConfigError>) -> Option<ImageConfig> {
    let Value::Map(map) = value else {
        findings.push(invalid("images", "must be an object"));
        return None;
    };

    let mut config = ImageConfig::default();

    for (key, value) in map {
        match key.as_str() {
            "formats" => assign(&mut config.formats, parse_image_formats(value, findings)),
            "widths" => assign(&mut config.widths, parse_image_widths(value, findings)),
            _ => {}
        }
    }

    Some(config)
}

pub(super) fn parse_motion(value: &Value, findings: &mut Vec<ConfigError>) -> Option<MotionConfig> {
    let Value::Map(map) = value else {
        findings.push(invalid("motion", "must be an object"));
        return None;
    };

    let mut config = MotionConfig::default();

    for (key, value) in map {
        if key == "styles" {
            assign(&mut config.styles, parse_motion_styles(value, findings));
        }
    }

    Some(config)
}

fn parse_motion_styles(value: &Value, findings: &mut Vec<ConfigError>) -> Option<MotionStyleMode> {
    let Value::Str(style) = value else {
        findings.push(invalid("motion.styles", "must be a string"));
        return None;
    };

    match style.as_ref() {
        "stylesheet" => Some(MotionStyleMode::Stylesheet),
        "inline" => Some(MotionStyleMode::Inline),
        _ => {
            findings.push(invalid("motion.styles", "must be `stylesheet` or `inline`"));
            None
        }
    }
}

pub(super) fn parse_css(value: &Value, findings: &mut Vec<ConfigError>) -> Option<CssConfig> {
    let Value::Map(map) = value else {
        findings.push(invalid("css", "must be an object"));
        return None;
    };

    let mut config = CssConfig::default();

    for (key, value) in map {
        match key.as_str() {
            "tokens" => assign(&mut config.tokens, parse_css_tokens(value, findings)),
            "validate" => assign(
                &mut config.validate,
                parse_bool(value, "css.validate", findings),
            ),
            _ => {}
        }
    }

    Some(config)
}

fn parse_css_tokens(
    value: &Value,
    findings: &mut Vec<ConfigError>,
) -> Option<BTreeMap<String, String>> {
    let Value::Map(map) = value else {
        findings.push(invalid("css.tokens", "must be an object"));
        return None;
    };

    let mut out = BTreeMap::new();

    for (key, val) in map {
        let Value::Str(value) = val else {
            findings.push(invalid(format!("css.tokens.{key}"), "must be a string"));
            continue;
        };
        out.insert(key.clone(), value.to_string());
    }

    Some(out)
}

pub(super) fn parse_design(
    value: &Value,
    root: Option<&Path>,
    findings: &mut Vec<ConfigError>,
) -> Option<DesignConfig> {
    let Value::Map(map) = value else {
        findings.push(invalid("design", "must be an object"));
        return None;
    };

    let mut config = DesignConfig::default();

    for (key, value) in map {
        if key == "system" {
            config.system = parse_design_system(value, root, findings);
        }
    }

    Some(config)
}

fn parse_design_system(
    value: &Value,
    root: Option<&Path>,
    findings: &mut Vec<ConfigError>,
) -> Option<PathBuf> {
    let Value::Str(path) = value else {
        findings.push(invalid("design.system", "must be a string"));
        return None;
    };

    match resolve_design_path(root, Path::new(path.as_ref())) {
        Ok(resolved) => Some(resolved),
        Err(error) => {
            findings.push(error);
            None
        }
    }
}

fn parse_image_widths(value: &Value, findings: &mut Vec<ConfigError>) -> Option<Vec<u32>> {
    let Value::List(list) = value else {
        findings.push(invalid(
            "images.widths",
            "must be an array of positive integers",
        ));
        return None;
    };

    let mut out = Vec::with_capacity(list.len());

    for (index, item) in list.iter().enumerate() {
        match item {
            Value::Int(n) if *n > 0 => out.push(*n as u32),
            Value::Float(f) if *f > 0.0 => out.push(*f as u32),
            _ => findings.push(invalid(
                format!("images.widths[{index}]"),
                "must be a positive integer",
            )),
        }
    }

    Some(out)
}

fn parse_image_formats(value: &Value, findings: &mut Vec<ConfigError>) -> Option<Vec<String>> {
    let Value::List(list) = value else {
        findings.push(invalid("images.formats", "must be an array of strings"));
        return None;
    };

    let mut out = Vec::with_capacity(list.len());

    for (index, item) in list.iter().enumerate() {
        let Value::Str(name) = item else {
            findings.push(invalid(
                format!("images.formats[{index}]"),
                "must be a string",
            ));
            continue;
        };
        let lower = name.to_ascii_lowercase();

        if !is_supported_image_format(&lower) {
            findings.push(invalid(
                format!("images.formats[{index}]"),
                "must be `webp` or `avif`",
            ));
            continue;
        }

        out.push(lower);
    }

    Some(out)
}

fn is_supported_image_format(format: &str) -> bool {
    format == "webp" || format == "avif"
}
