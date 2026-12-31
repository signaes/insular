//! Salt feature usage types and deterministic bundle hashing.

use super::*;
use crate::runtime::js_bundle::Fnv1a64;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
/// Usage of salt features extracted from a rendered page.
pub struct SaltUsage {
    /// Action names referenced by salt bindings.
    pub actions: BTreeSet<String>,

    /// Modifier names referenced by salt bindings.
    pub modifiers: BTreeSet<String>,

    /// Scope kinds referenced by salt bindings.
    pub scopes: BTreeSet<String>,

    /// Whether `:bridge` link/form interception is used.
    pub bridge_links: bool,

    /// Whether `:bridge-stream` SSE updates are used.
    pub bridge_stream: bool,
}

impl SaltUsage {
    /// Return `true` when no salt features are used.
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
            && self.modifiers.is_empty()
            && self.scopes.is_empty()
            && !self.bridge_links
            && !self.bridge_stream
    }

    /// Return a stable, deterministic hash of this usage.
    ///
    /// The hash is used to name the per-page salt bundle so that pages with
    /// identical usage share a single file. `BTreeSet` iteration is sorted, so
    /// the resulting name is deterministic without depending on insertion
    /// order.
    pub fn hash(&self) -> String {
        let mut hasher = Fnv1a64::new();

        for action in &self.actions {
            hasher.write(action.as_bytes());
            hasher.write(b",");
        }

        hasher.write(b"|");

        for modifier in &self.modifiers {
            hasher.write(modifier.as_bytes());
            hasher.write(b",");
        }

        hasher.write(b"|");

        for scope in &self.scopes {
            hasher.write(scope.as_bytes());
            hasher.write(b",");
        }

        hasher.write(b"|");

        if self.bridge_links {
            hasher.write(b"bridge-links");
        }

        hasher.write(b"|");

        if self.bridge_stream {
            hasher.write(b"bridge-stream");
        }

        format!("{:016x}", hasher.finish())
    }
}
