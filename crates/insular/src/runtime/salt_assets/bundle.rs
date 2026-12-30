use super::mount::registry_and_mount;
use super::*;

const BRIDGE_ACTIONS: &[&str] = &[
    "get",
    "post",
    "request",
    "get-component",
    "post-component",
    "put-component",
];

/// Actions defined by the salt client bundle.
const KNOWN_ACTIONS: &[&str] = &[
    "toggle",
    "toggle-exclusive",
    "show",
    "hide",
    "add-class",
    "remove-class",
    "set-attr",
    "set-url",
    "send",
    "get",
    "post",
    "request",
    "get-component",
    "post-component",
    "put-component",
];

/// Modifiers defined by the salt client bundle.
const KNOWN_MODIFIERS: &[&str] = &[
    "prevent-default",
    "stop-propagation",
    "stop-immediate-propagation",
];

/// Scopes defined by the salt client bundle.
const KNOWN_SCOPES: &[&str] = &["parent", "closest", "children", "siblings"];

/// Generate a single ESM bundle containing only the used salt features.
///
/// An empty usage produces an empty bundle: pages without salt load no script
/// and the build emits no bundle file for them. Action, modifier and scope
/// names outside the salt registry are ignored: a TSX island uses the same
/// `data-insular-salt-*` attribute namespace for its component transitions,
/// and emitting registry entries for those names references undefined
/// functions.
pub fn generate_bundle(usage: &SaltUsage) -> String {
    if usage.is_empty() {
        return String::new();
    }

    let mut usage = usage.clone();
    usage
        .actions
        .retain(|name| KNOWN_ACTIONS.contains(&name.as_str()));
    usage
        .modifiers
        .retain(|name| KNOWN_MODIFIERS.contains(&name.as_str()));
    usage
        .scopes
        .retain(|name| KNOWN_SCOPES.contains(&name.as_str()));

    let usage = &usage;
    let mut parts = Vec::new();

    // Core always needs the keyboard filter matcher.
    parts.push(include_salt_module("filters/keyboard.js"));
    parts.push(include_salt_module("core.js"));

    if needs_targets_module(usage) {
        parts.push(include_salt_module("targets.js"));
    }

    if needs_bridge_module(usage) {
        parts.push(include_salt_module("view-transitions.js"));
        parts.push(include_salt_module("bridge.js"));
    }

    if usage.bridge_links {
        parts.push(include_salt_module("bridge-links.js"));
    }

    if usage.bridge_stream {
        parts.push(include_salt_module("view-transitions.js"));
        parts.push(include_salt_module("bridge-stream.js"));
    }

    for action in &usage.actions {
        let path = format!("actions/{action}.js");
        parts.push(include_salt_module(&path));
    }

    if !usage.scopes.is_empty() {
        parts.push(include_salt_module("scopes.js"));
    }

    for scope in &usage.scopes {
        let path = format!("scopes/{scope}.js");
        parts.push(include_salt_module(&path));
    }

    for modifier in &usage.modifiers {
        let path = format!("modifiers/{modifier}.js");
        parts.push(include_salt_module(&path));
    }

    parts.push(registry_and_mount(usage));

    parts.join("\n")
}

fn needs_targets_module(usage: &SaltUsage) -> bool {
    !usage.actions.is_empty() || usage.bridge_links
}

fn needs_bridge_module(usage: &SaltUsage) -> bool {
    usage
        .actions
        .iter()
        .any(|action| BRIDGE_ACTIONS.contains(&action.as_str()))
        || usage.bridge_links
}

/// Return the file name for the salt bundle that serves the given usage.
pub fn bundle_name(usage: &SaltUsage) -> String {
    format!("salt-{}.js", usage.hash())
}

pub(super) fn include_salt_module(relative_path: &str) -> String {
    let content = match relative_path {
        "core.js" => include_str!("../../../js/salt/dist/core.js"),
        "filters/keyboard.js" => include_str!("../../../js/salt/dist/filters/keyboard.js"),
        "targets.js" => include_str!("../../../js/salt/dist/targets.js"),
        "actions/toggle.js" => include_str!("../../../js/salt/dist/actions/toggle.js"),
        "actions/toggle-exclusive.js" => {
            include_str!("../../../js/salt/dist/actions/toggle-exclusive.js")
        }
        "actions/show.js" => include_str!("../../../js/salt/dist/actions/show.js"),
        "actions/hide.js" => include_str!("../../../js/salt/dist/actions/hide.js"),
        "actions/add-class.js" => include_str!("../../../js/salt/dist/actions/add-class.js"),
        "actions/remove-class.js" => {
            include_str!("../../../js/salt/dist/actions/remove-class.js")
        }
        "actions/set-attr.js" => include_str!("../../../js/salt/dist/actions/set-attr.js"),
        "actions/set-url.js" => include_str!("../../../js/salt/dist/actions/set-url.js"),
        "actions/send.js" => include_str!("../../../js/salt/dist/actions/send.js"),
        "actions/get.js" => include_str!("../../../js/salt/dist/actions/get.js"),
        "actions/post.js" => include_str!("../../../js/salt/dist/actions/post.js"),
        "actions/request.js" => include_str!("../../../js/salt/dist/actions/request.js"),
        "actions/get-component.js" => {
            include_str!("../../../js/salt/dist/actions/get-component.js")
        }
        "actions/post-component.js" => {
            include_str!("../../../js/salt/dist/actions/post-component.js")
        }
        "actions/put-component.js" => {
            include_str!("../../../js/salt/dist/actions/put-component.js")
        }
        "bridge.js" => include_str!("../../../js/salt/dist/bridge.js"),
        "bridge-links.js" => include_str!("../../../js/salt/dist/bridge-links.js"),
        "bridge-stream.js" => include_str!("../../../js/salt/dist/bridge-stream.js"),
        "view-transitions.js" => include_str!("../../../js/salt/dist/view-transitions.js"),
        "modifiers/prevent-default.js" => {
            include_str!("../../../js/salt/dist/modifiers/prevent-default.js")
        }
        "modifiers/stop-propagation.js" => {
            include_str!("../../../js/salt/dist/modifiers/stop-propagation.js")
        }
        "modifiers/stop-immediate-propagation.js" => {
            include_str!("../../../js/salt/dist/modifiers/stop-immediate-propagation.js")
        }
        "scopes.js" => include_str!("../../../js/salt/dist/scopes.js"),
        "scopes/parent.js" => include_str!("../../../js/salt/dist/scopes/parent.js"),
        "scopes/closest.js" => include_str!("../../../js/salt/dist/scopes/closest.js"),
        "scopes/children.js" => include_str!("../../../js/salt/dist/scopes/children.js"),
        "scopes/siblings.js" => include_str!("../../../js/salt/dist/scopes/siblings.js"),
        _ => return String::new(),
    };

    strip_module_borders(content)
}

fn strip_module_borders(source: &str) -> String {
    source
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim_start();
            let leading_spaces = &line[..line.len() - trimmed.len()];

            if trimmed.starts_with("import ") {
                return None;
            }

            match trimmed.strip_prefix("export ") {
                Some(rest) if rest.starts_with('{') => None,
                Some(rest) => Some(format!("{leading_spaces}{rest}")),
                None => Some(line.to_string()),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
