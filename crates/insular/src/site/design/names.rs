use super::*;

pub(super) fn as_string_key(value: &serde_yaml::Value) -> Result<String, DesignError> {
    match value {
        Value::String(s) => Ok(s.clone()),
        _ => Err(DesignError::InvalidToken {
            path: "<root>".to_string(),
            message: "token section names must be strings".to_string(),
        }),
    }
}

pub(super) fn scalar_key(value: &serde_yaml::Value) -> Result<String, DesignError> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(DesignError::InvalidToken {
            path: "<root>".to_string(),
            message: "token keys must be strings or numbers".to_string(),
        }),
    }
}

pub(super) fn value_to_string(value: &serde_yaml::Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        _ => serde_yaml::to_string(value)
            .unwrap_or_default()
            .trim()
            .to_string(),
    }
}

pub(super) fn default_font_family() -> String {
    r#"system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif"#.to_string()
}

/// Append a system font stack unless the family already ends with a generic
/// family.
pub fn format_font_family(raw: &str) -> String {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return default_font_family();
    }

    let lowered = trimmed.to_lowercase();
    let generics = [
        "sans-serif",
        "serif",
        "monospace",
        "cursive",
        "fantasy",
        "system-ui",
    ];

    if generics.iter().any(|g| lowered.ends_with(g)) {
        return trimmed.to_string();
    }

    format!("{trimmed}, {}", default_font_family())
}

pub(super) fn camel_to_kebab(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);

    for (i, ch) in s.chars().enumerate() {
        if !ch.is_uppercase() {
            out.push(ch);
            continue;
        }

        if i > 0 {
            out.push('-');
        }

        out.push(ch.to_ascii_lowercase());
    }
    out
}

/// Singularize common plural token section names.
///
/// DESIGN.md sections like `colors` produce CSS variables such as
/// `--color-primary`, while already-singular sections like `typography` are
/// left unchanged.
pub(super) fn singularize(s: &str) -> String {
    match s {
        "colors" => "color".to_string(),
        "components" => "component".to_string(),
        "shadows" => "shadow".to_string(),
        "spaces" => "space".to_string(),
        "sizes" => "size".to_string(),
        "fonts" => "font".to_string(),
        _ => s.to_string(),
    }
}

// Aliases for serde_yaml variants to keep the code readable.
