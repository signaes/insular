//! Design-system token processing.
//!
//! Supports a single [DESIGN.md](https://github.com/google-labs-code/design.md)
//! file per project. YAML front matter is parsed into CSS custom properties and
//! emitted as `out/insular-tokens.css`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A loaded `DESIGN.md` file with its resolved path and parsed token map.
#[derive(Debug, Clone)]
pub struct DesignSystem {
    /// Absolute path to the source file.
    pub path: PathBuf,

    /// Flattened token map: dotted YAML path → raw value string.
    pub tokens: BTreeMap<String, String>,
}

impl DesignSystem {
    /// Load and parse a `DESIGN.md` file.
    ///
    /// Returns `None` if the file does not exist. Returns an error if the file
    /// exists but cannot be read or parsed.
    pub fn load(path: &Path) -> Result<Option<Self>, DesignError> {
        if !path.exists() {
            return Ok(None);
        }

        let source = std::fs::read_to_string(path)
            .map_err(|err| DesignError::Io(path.to_path_buf(), err))?;
        let front_matter = extract_front_matter(&source)?;
        let yaml: serde_yaml::Value = serde_yaml::from_str(&front_matter)
            .map_err(|err| DesignError::Yaml(path.to_path_buf(), err))?;

        let tokens = flatten_tokens(&yaml)?;
        Ok(Some(Self {
            path: path.to_path_buf(),
            tokens,
        }))
    }

    /// Generate the `:root` CSS block for these tokens.
    ///
    /// Token references like `{colors.primary}` are resolved against the token
    /// map. Unresolved references are left as-is and the caller is expected to
    /// report them.
    pub fn to_css(&self) -> String {
        let resolved = resolve_references(&self.tokens);
        let mut lines = vec![":root {".to_string()];
        for (key, value) in &resolved {
            lines.push(format!("  --{key}: {value};"));
        }
        lines.push("}".to_string());
        lines.join("\n")
    }
}

/// Error loading or parsing a `DESIGN.md` file.
#[derive(Debug)]
pub enum DesignError {
    /// File I/O error.
    Io(PathBuf, std::io::Error),

    /// YAML parsing error.
    Yaml(PathBuf, serde_yaml::Error),

    /// Missing or malformed front matter.
    FrontMatter(String),

    /// A token value is not a supported scalar or object.
    InvalidToken {
        /// Dotted path to the offending token.
        path: String,
        /// Human-readable reason.
        message: String,
    },
}

impl std::fmt::Display for DesignError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(path, err) => write!(f, "cannot read {}: {err}", path.display()),
            Self::Yaml(path, err) => write!(f, "cannot parse YAML in {}: {err}", path.display()),
            Self::FrontMatter(msg) => write!(f, "front matter: {msg}"),
            Self::InvalidToken { path, message } => write!(f, "invalid token `{path}`: {message}"),
        }
    }
}

impl std::error::Error for DesignError {}

/// Extract the YAML front matter from a `DESIGN.md` source.
///
/// Front matter is delimited by `---` at the very start of the file and a
/// closing `---`. The returned string does not include the delimiters.
fn extract_front_matter(source: &str) -> Result<String, DesignError> {
    let range = front_matter_range(source).ok_or_else(|| {
        DesignError::FrontMatter("DESIGN.md has no valid YAML front matter".to_string())
    })?;
    Ok(source[range.0..range.1].to_string())
}

/// Locate the byte range of the YAML front matter content in `source`.
///
/// Returns `Some((start, end))` where `start` and `end` are byte offsets of
/// the content between the opening and closing `---` delimiters. Returns
/// `None` if there is no front matter. The delimiters themselves are not
/// included in the range.
pub fn front_matter_range(source: &str) -> Option<(usize, usize)> {
    if !source.starts_with("---") {
        return None;
    }
    let after_open = source.find('\n').map(|i| i + 1)?;
    let close = source[after_open..].find("\n---")?;
    Some((after_open, after_open + close))
}

/// Flatten the parsed YAML into dotted token keys and raw values.
fn flatten_tokens(value: &serde_yaml::Value) -> Result<BTreeMap<String, String>, DesignError> {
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

/// Resolve `{section.name}` references inside token values.
fn resolve_references(tokens: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut resolved = BTreeMap::new();
    for (key, value) in tokens {
        resolved.insert(key.clone(), resolve_value(value, tokens));
    }
    resolved
}

fn resolve_value(value: &str, tokens: &BTreeMap<String, String>) -> String {
    let mut result = value.to_string();
    let mut start = 0;
    while let Some(open) = result[start..].find('{') {
        let open = start + open;
        let Some(close) = result[open..].find('}') else {
            break;
        };
        let close = open + close;
        let ref_path = &result[open + 1..close];
        let css_key = reference_to_css_key(ref_path.trim());
        if tokens.get(&css_key).is_some() {
            let replacement = format!("var(--{css_key})");
            result.replace_range(open..=close, &replacement);
            start = open + replacement.len();
        } else {
            // Leave unresolved reference in place; the caller can warn.
            start = close + 1;
        }
    }
    result
}

/// Convert a token reference path like `colors.primary` or
/// `components.button-primary.backgroundColor` into the dashed CSS key used in
/// the token map (`color-primary`, `component-button-primary-background-color`).
fn reference_to_css_key(path: &str) -> String {
    let mut parts = path.split('.').peekable();
    let first = parts.next().unwrap_or(path);
    let mut out = singularize(first);
    for part in parts {
        out.push('-');
        out.push_str(&camel_to_kebab(part));
    }
    out
}

fn as_string_key(value: &serde_yaml::Value) -> Result<String, DesignError> {
    match value {
        Value::String(s) => Ok(s.clone()),
        _ => Err(DesignError::InvalidToken {
            path: "<root>".to_string(),
            message: "token section names must be strings".to_string(),
        }),
    }
}

fn scalar_key(value: &serde_yaml::Value) -> Result<String, DesignError> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(DesignError::InvalidToken {
            path: "<root>".to_string(),
            message: "token keys must be strings or numbers".to_string(),
        }),
    }
}

fn value_to_string(value: &serde_yaml::Value) -> String {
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

fn default_font_family() -> String {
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

fn camel_to_kebab(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for (i, ch) in s.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                out.push('-');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Singularize common plural token section names.
///
/// DESIGN.md sections like `colors` produce CSS variables such as
/// `--color-primary`, while already-singular sections like `typography` are
/// left unchanged.
fn singularize(s: &str) -> String {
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
use serde_yaml::Value;

#[cfg(test)]
mod tests {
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
            serde_yaml::from_str("colors:\n  primary: '#1A1C2E'\n  secondary: '#6C7278'\n")
                .unwrap();
        let tokens = flatten_tokens(&yaml).unwrap();
        assert_eq!(tokens.get("color-primary"), Some(&"#1A1C2E".to_string()));
        assert_eq!(tokens.get("color-secondary"), Some(&"#6C7278".to_string()));
    }

    #[test]
    fn flattens_nested_scalar_section() {
        let yaml: serde_yaml::Value =
            serde_yaml::from_str("colors:\n  gray:\n    100: '#f8f9fa'\n    900: '#212529'\n")
                .unwrap();
        let tokens = flatten_tokens(&yaml).unwrap();
        assert_eq!(tokens.get("color-gray-100"), Some(&"#f8f9fa".to_string()));
        assert_eq!(tokens.get("color-gray-900"), Some(&"#212529".to_string()));
    }

    #[test]
    fn typography_uses_defaults() {
        let yaml: serde_yaml::Value =
            serde_yaml::from_str("typography:\n  body-md:\n    fontFamily: 'Public Sans'\n")
                .unwrap();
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
}
