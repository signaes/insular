use super::*;

/// Errors that can occur while indexing a site.
#[derive(Debug, Clone, PartialEq)]
pub enum IndexError {
    /// A page sidecar has no matching `.html` file.
    OrphanSidecar {
        /// Root-relative path to the sidecar.
        path: PathBuf,
    },

    /// A dynamic page template has no matching sidecar.
    MissingDynamicSidecar {
        /// Root-relative path to the template.
        path: PathBuf,
    },

    /// A dynamic route parameter name is invalid.
    InvalidDynamicParam {
        /// Root-relative path to the template.
        path: PathBuf,

        /// The offending parameter token.
        param: String,
    },

    /// A data file stem is not a valid identifier.
    InvalidDataStem {
        /// Root-relative path to the data file.
        path: PathBuf,
    },

    /// A collection record is not a JSON object.
    InvalidCollectionRecord {
        /// Root-relative path to the record.
        path: PathBuf,
    },
}

impl std::fmt::Display for IndexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IndexError::OrphanSidecar { path } => {
                write!(f, "sidecar `{}` has no matching page", path.display())
            }
            IndexError::MissingDynamicSidecar { path } => {
                write!(
                    f,
                    "dynamic route `{}` is missing its sidecar",
                    path.display()
                )
            }
            IndexError::InvalidDynamicParam { path, param } => {
                write!(
                    f,
                    "dynamic route `{}` has invalid parameter `{}`",
                    path.display(),
                    param
                )
            }
            IndexError::InvalidDataStem { path } => {
                write!(
                    f,
                    "data file `{}` stem is not a valid identifier",
                    path.display()
                )
            }
            IndexError::InvalidCollectionRecord { path } => {
                write!(
                    f,
                    "collection record `{}` must be a JSON object",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for IndexError {}
