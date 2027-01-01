//! Build-time and runtime generation of the motion client bundle.
//!
//! The motion runtime is standalone and tree-shaken per feature, like salt:
//! pages scan `data-insular-motion` configs in rendered output and receive one
//! `motion-<hash>.js` bundle containing only the feature modules they use.
//! Pages without motion receive no motion script or style block.

use insular_core::Value;

mod bundle;
mod inject;
mod styles;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
mod usage;
mod usage_collect;

pub use self::bundle::{bundle_name, generate_bundle};
pub use self::inject::{
    inject_motion_rule_styles, inject_motion_rule_styles_nodes, inject_motion_script,
    inject_motion_script_nodes, inject_motion_styles, inject_motion_styles_nodes,
};
pub use self::styles::{
    MOTION_CSS_ASSET_BUDGET, MotionStyles, collect_styles_from_html, collect_styles_from_nodes,
    styles_name,
};
pub use self::usage::{MotionFeature, MotionUsage};
pub use self::usage_collect::{
    collect_usage, collect_usage_from_nodes, collect_usage_from_template,
};

/// Scan rendered HTML for motion usage.
pub fn collect_usage_from_html(html: &str) -> MotionUsage {
    collect_usage(html)
}

fn collect_config_usage(
    config: &std::collections::BTreeMap<String, Value>,
    usage: &mut MotionUsage,
) {
    usage.features.insert(MotionFeature::Tween);

    if config.contains_key("exit") {
        usage.features.insert(MotionFeature::Presence);
    }

    if config.contains_key("whileHover")
        || config.contains_key("whileTap")
        || config.contains_key("whileFocus")
    {
        usage.features.insert(MotionFeature::Gesture);
    }

    if config.contains_key("pathDraw") || config.contains_key("pathFollow") {
        usage.features.insert(MotionFeature::Path);
    }

    if let Some(Value::Map(transition)) = config.get("transition") {
        let spring = matches!(
            transition.get("type"),
            Some(Value::Str(kind)) if kind.as_ref() == "spring"
        ) || transition.contains_key("stiffness")
            || transition.contains_key("damping")
            || transition.contains_key("mass");

        if spring {
            usage.features.insert(MotionFeature::Spring);
        }
    }
}

fn has_feature(usage: &MotionUsage, feature: MotionFeature) -> bool {
    usage.features.contains(&feature)
}
