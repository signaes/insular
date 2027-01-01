use std::collections::BTreeSet;

use crate::runtime::js_bundle::Fnv1a64;

/// A motion runtime feature included in a per-page bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MotionFeature {
    /// Base motion support and the tween driver.
    Tween,

    /// Spring physics transitions.
    Spring,

    /// Hover, press/tap and focus gestures.
    Gesture,

    /// Exit animations coordinated with DOM removal.
    Presence,

    /// SVG stroke drawing and motion along a path.
    Path,
}

impl MotionFeature {
    /// Stable feature name used in manifests and bundle hashes.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tween => "tween",
            Self::Spring => "spring",
            Self::Gesture => "gesture",
            Self::Presence => "presence",
            Self::Path => "path",
        }
    }
}

/// Motion features referenced by a rendered page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MotionUsage {
    /// Used motion features in sorted order.
    pub features: BTreeSet<MotionFeature>,
}

impl MotionUsage {
    /// Return `true` when no motion component is used.
    pub fn is_empty(&self) -> bool {
        self.features.is_empty()
    }

    /// Return feature names in deterministic sorted order.
    pub fn feature_names(&self) -> BTreeSet<String> {
        self.features
            .iter()
            .map(|feature| feature.as_str().to_string())
            .collect()
    }

    /// Return a stable deterministic hash of the feature set.
    pub fn hash(&self) -> String {
        let mut hasher = Fnv1a64::new();

        for feature in &self.features {
            hasher.write(feature.as_str().as_bytes());
            hasher.write(b",");
        }

        format!("{:016x}", hasher.finish())
    }
}
