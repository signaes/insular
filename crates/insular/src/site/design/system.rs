use super::flatten::flatten_tokens;
use super::frontmatter::extract_front_matter;
use super::names::{camel_to_kebab, singularize};
use super::*;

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

/// Resolve `{section.name}` references inside token values.
pub(super) fn resolve_references(tokens: &BTreeMap<String, String>) -> BTreeMap<String, String> {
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
