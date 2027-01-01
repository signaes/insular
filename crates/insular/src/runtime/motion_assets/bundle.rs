use super::*;
use crate::runtime::js_bundle::strip_module_borders;

/// Generate a standalone tree-shaken motion bundle for the given usage.
///
/// An empty usage produces an empty bundle: pages without motion emit no
/// motion script.
pub fn generate_bundle(usage: &MotionUsage) -> String {
    if usage.is_empty() {
        return String::new();
    }

    let mut parts = Vec::new();
    parts.push(include_motion_module("style.js"));
    parts.push(include_motion_module("state.js"));
    parts.push(include_motion_module("driver.js"));

    if has_feature(usage, MotionFeature::Spring) {
        parts.push(include_motion_module("spring.js"));
    }

    if has_feature(usage, MotionFeature::Gesture) {
        parts.push(include_motion_module("gesture.js"));
    }

    if has_feature(usage, MotionFeature::Presence) {
        parts.push(include_motion_module("presence.js"));
    }

    if has_feature(usage, MotionFeature::Path) {
        parts.push(include_motion_module("path.js"));
    }

    parts.push(include_motion_module("core.js"));
    parts.push(mount_script(usage));

    parts.join("\n")
}

pub(super) fn include_motion_module(name: &str) -> String {
    let content = match name {
        "style.js" => include_str!("../../../js/runtime/dist/motion/style.js"),
        "state.js" => include_str!("../../../js/runtime/dist/motion/state.js"),
        "driver.js" => include_str!("../../../js/runtime/dist/motion/driver.js"),
        "spring.js" => include_str!("../../../js/runtime/dist/motion/spring.js"),
        "gesture.js" => include_str!("../../../js/runtime/dist/motion/gesture.js"),
        "presence.js" => include_str!("../../../js/runtime/dist/motion/presence.js"),
        "path.js" => include_str!("../../../js/runtime/dist/motion/path.js"),
        "core.js" => include_str!("../../../js/runtime/dist/motion/core.js"),
        _ => return String::new(),
    };

    strip_module_borders(content)
}

fn mount_script(usage: &MotionUsage) -> String {
    let mut script = String::new();

    if has_feature(usage, MotionFeature::Presence) {
        script.push_str("installMotionExitHook();\n");
    }

    script.push_str(
        r#"mountMotion(document);
document.addEventListener("insular:render", (event) => {
  const target = event.target;
  if (target && typeof target.querySelectorAll === "function") {
    mountMotion(target);
  }
});
"#,
    );
    script
}

/// Return the deterministic file name for a motion bundle.
pub fn bundle_name(usage: &MotionUsage) -> String {
    format!("motion-{}.js", usage.hash())
}
