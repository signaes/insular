//! Error type for view engine loading and rendering.

use insular_core::{Diagnostic, TemplateError};

use crate::runtime::config::ConfigError;
use crate::runtime::js_view_codegen::JsCodegenError;

/// Errors that can occur while loading or rendering through `ViewEngine`.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewEngineError {
    /// Configuration error.
    Config(ConfigError),

    /// Site indexing error.
    Index(crate::runtime::index::IndexError),

    /// Template parse or analysis error.
    Template(TemplateError),

    /// A requested component, page, or layout was not found.
    NotFound {
        /// What kind of resource was missing.
        kind: &'static str,

        /// The name or path that was requested.
        name: String,
    },

    /// One or more diagnostics from rendering.
    Diagnostics(Vec<Diagnostic>),

    /// JavaScript view generation failed for an island component.
    JsCodegen(JsCodegenError),
}

impl std::fmt::Display for ViewEngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViewEngineError::Config(err) => write!(f, "{err}"),
            ViewEngineError::Index(err) => write!(f, "{err}"),
            ViewEngineError::Template(err) => write!(f, "{err}"),
            ViewEngineError::NotFound { kind, name } => {
                write!(f, "{kind} `{name}` not found")
            }
            ViewEngineError::JsCodegen(err) => write!(f, "{err}"),
            ViewEngineError::Diagnostics(diagnostics) => {
                let text: String = diagnostics
                    .iter()
                    .map(|diagnostic| {
                        format!(
                            "{}:{}:{}: {}\n",
                            diagnostic.path.display(),
                            diagnostic.line,
                            diagnostic.column,
                            diagnostic.message
                        )
                    })
                    .collect();
                f.write_str(&text)
            }
        }
    }
}

impl std::error::Error for ViewEngineError {}

impl From<ConfigError> for ViewEngineError {
    fn from(err: ConfigError) -> Self {
        ViewEngineError::Config(err)
    }
}

impl From<crate::runtime::index::IndexError> for ViewEngineError {
    fn from(err: crate::runtime::index::IndexError) -> Self {
        ViewEngineError::Index(err)
    }
}

impl From<TemplateError> for ViewEngineError {
    fn from(err: TemplateError) -> Self {
        ViewEngineError::Template(err)
    }
}

impl From<JsCodegenError> for ViewEngineError {
    fn from(err: JsCodegenError) -> Self {
        ViewEngineError::JsCodegen(err)
    }
}
