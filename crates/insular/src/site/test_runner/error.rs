use super::*;

/// Error returned while discovering or running component snapshot tests.
#[derive(Debug)]
pub enum TestRunnerError {
    /// A fixture file could not be read.
    ReadFixture {
        /// Path to the fixture file.
        path: PathBuf,

        /// Underlying I/O error.
        source: std::io::Error,
    },

    /// A fixture file contained invalid JSON.
    InvalidJson {
        /// Path to the fixture file.
        path: PathBuf,

        /// Underlying JSON error.
        source: insular_core::JsonError,
    },

    /// A fixture's top-level JSON value was not an object.
    FixtureNotObject {
        /// Path to the fixture file.
        path: PathBuf,
    },

    /// A fixture's `props` field was not an object.
    PropsNotObject {
        /// Path to the fixture file.
        path: PathBuf,
    },

    /// A fixture's `slots` field was not an object.
    SlotsNotObject {
        /// Path to the fixture file.
        path: PathBuf,
    },

    /// A fixture's `js` field was not a boolean.
    JsNotBoolean {
        /// Path to the fixture file.
        path: PathBuf,
    },

    /// A fixture slot value was not a string.
    SlotNotString {
        /// Path to the fixture file.
        path: PathBuf,
    },

    /// A fixture slot string could not be parsed as HTML.
    InvalidSlotHtml {
        /// Path to the fixture file.
        path: PathBuf,

        /// Parser error message.
        message: String,
    },

    /// A component template could not be parsed.
    TemplateParse {
        /// Path to the component template.
        path: PathBuf,

        /// Semicolon-separated diagnostic messages.
        messages: String,
    },

    /// Sidecar or fixture prop validation failed.
    PropValidation {
        /// One finding per problem, each prefixed by its source location.
        findings: Vec<String>,
    },
}

impl std::fmt::Display for TestRunnerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadFixture { path, source } => {
                write!(f, "cannot read {}: {source}", path.display())
            }
            Self::InvalidJson { path, source } => {
                write!(f, "invalid JSON in {}: {source}", path.display())
            }
            Self::FixtureNotObject { path } => {
                write!(f, "fixture {} must be a JSON object", path.display())
            }
            Self::PropsNotObject { path } => {
                write!(f, "'props' in {} must be an object", path.display())
            }
            Self::SlotsNotObject { path } => {
                write!(f, "'slots' in {} must be an object", path.display())
            }
            Self::JsNotBoolean { path } => {
                write!(f, "'js' in {} must be a boolean", path.display())
            }
            Self::SlotNotString { path } => {
                write!(f, "slot value in {} must be a string", path.display())
            }
            Self::InvalidSlotHtml { path, message } => {
                write!(f, "cannot parse slot in {}: {message}", path.display())
            }
            Self::TemplateParse { path, messages } => {
                write!(f, "cannot parse {}: {messages}", path.display())
            }
            Self::PropValidation { findings } => {
                write!(f, "prop validation failed: {}", findings.join("; "))
            }
        }
    }
}

impl From<insular_core::TemplateError> for TestRunnerError {
    fn from(err: insular_core::TemplateError) -> Self {
        let path = err
            .diagnostics
            .first()
            .map(|diagnostic| diagnostic.path.clone())
            .unwrap_or_default();
        let messages = err
            .diagnostics
            .into_iter()
            .map(|diagnostic| diagnostic.message)
            .collect::<Vec<_>>()
            .join("; ");
        Self::TemplateParse { path, messages }
    }
}

impl std::error::Error for TestRunnerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadFixture { source, .. } => Some(source),
            Self::InvalidJson { source, .. } => Some(source),
            Self::FixtureNotObject { .. }
            | Self::PropsNotObject { .. }
            | Self::SlotsNotObject { .. }
            | Self::JsNotBoolean { .. }
            | Self::SlotNotString { .. }
            | Self::InvalidSlotHtml { .. }
            | Self::TemplateParse { .. }
            | Self::PropValidation { .. } => None,
        }
    }
}
