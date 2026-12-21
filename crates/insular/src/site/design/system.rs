//! Loading and CSS rendering for `DESIGN.md` files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use design_md::GenericErrors;

/// A loaded `DESIGN.md` file with its resolved path and parsed token map.
#[derive(Debug, Clone)]
pub struct DesignSystem {
    /// Absolute path to the source file.
    pub path: PathBuf,

    /// Flattened token map: CSS custom-property name → raw value.
    pub tokens: BTreeMap<String, String>,
}

impl DesignSystem {
    /// Load and parse a `DESIGN.md` file.
    ///
    /// Returns `None` if the file does not exist. Returns an error if the file
    /// exists but cannot be read, parsed, or flattened.
    pub fn load(path: &Path) -> Result<Option<Self>, DesignError> {
        if !path.exists() {
            return Ok(None);
        }

        let source = std::fs::read_to_string(path)
            .map_err(|err| DesignError::Io(path.to_path_buf(), err))?;
        let doc = design_md::parse_generic(&source)
            .map_err(|err| DesignError::Generic(path.to_path_buf(), err))?;
        let tokens = doc
            .flatten()
            .map_err(|err| DesignError::Generic(path.to_path_buf(), err))?;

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
        let resolved = design_md::resolve_references(&self.tokens);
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

    /// Generic `DESIGN.md` parse or flatten error.
    Generic(PathBuf, GenericErrors),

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
            Self::Generic(path, err) => write!(f, "cannot parse {}: {err}", path.display()),
            Self::FrontMatter(msg) => write!(f, "front matter: {msg}"),
            Self::InvalidToken { path, message } => write!(f, "invalid token `{path}`: {message}"),
        }
    }
}

impl std::error::Error for DesignError {}
