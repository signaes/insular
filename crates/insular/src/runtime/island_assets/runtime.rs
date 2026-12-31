/// Embedded island runtime modules copied to `out/islands/` when a page uses
/// an island. These are generated from `crates/insular/js/runtime/src/` and
/// checked in under `crates/insular/js/runtime/dist/` so that `insular build`
/// and `insular gallery` have no runtime dependency on Deno or Node.
const RUNTIME_JS: &str = include_str!("../../../js/runtime/dist/runtime.js");
const VDOM_JS: &str = include_str!("../../../js/runtime/dist/vdom.js");
const EXPR_JS: &str = include_str!("../../../js/runtime/dist/expr.js");
const DIFFPATCH_JS: &str = include_str!("../../../js/runtime/dist/diffpatch.js");
const ISLAND_JS: &str = include_str!("../../../js/runtime/dist/island.js");
const EVENTS_JS: &str = include_str!("../../../js/runtime/dist/events.js");
const FOCUS_JS: &str = include_str!("../../../js/runtime/dist/focus.js");
const DRAG_JS: &str = include_str!("../../../js/runtime/dist/drag.js");
const COMPONENT_JS: &str = include_str!("../../../js/runtime/dist/component.js");
const BRIDGE_JS: &str = include_str!("../../../js/runtime/dist/bridge.js");
const EFFECTS_JS: &str = include_str!("../../../js/runtime/dist/effects.js");
const CHANNEL_JS: &str = include_str!("../../../js/runtime/dist/channel.js");

/// All runtime modules as `(filename, content)` pairs.
pub const RUNTIME_MODULES: &[(&str, &[u8])] = &[
    ("runtime.js", RUNTIME_JS.as_bytes()),
    ("vdom.js", VDOM_JS.as_bytes()),
    ("expr.js", EXPR_JS.as_bytes()),
    ("diffpatch.js", DIFFPATCH_JS.as_bytes()),
    ("island.js", ISLAND_JS.as_bytes()),
    ("events.js", EVENTS_JS.as_bytes()),
    ("focus.js", FOCUS_JS.as_bytes()),
    ("drag.js", DRAG_JS.as_bytes()),
    ("component.js", COMPONENT_JS.as_bytes()),
    ("bridge.js", BRIDGE_JS.as_bytes()),
    ("effects.js", EFFECTS_JS.as_bytes()),
    ("channel.js", CHANNEL_JS.as_bytes()),
];
