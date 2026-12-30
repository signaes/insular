use super::*;

pub(super) fn registry_and_mount(usage: &SaltUsage) -> String {
    let mut actions = Vec::new();

    for action in &usage.actions {
        let js_name = action_to_identifier(action);
        actions.push(format!("  \"{action}\": {js_name}"));
    }

    let mut modifiers = Vec::new();

    for modifier in &usage.modifiers {
        let js_name = modifier_to_identifier(modifier);
        modifiers.push(format!("  \"{modifier}\": {js_name}"));
    }

    let scope_registry = if usage.scopes.is_empty() {
        String::new()
    } else {
        let entries: Vec<_> = usage
            .scopes
            .iter()
            .map(|scope| {
                let js_name = scope_to_identifier(scope);
                format!("  {scope}: {js_name}")
            })
            .collect();
        format!(
            "\nglobalThis.__insularScopeRegistry = {{\n{}\n}};\n",
            entries.join(",\n")
        )
    };

    let mut bridge_links_setup = String::new();

    if usage.bridge_links {
        bridge_links_setup = r#"mountBridgeLinks(document);
document.addEventListener("insular:render", (event) => {
  mountBridgeLinks(event.target);
});
"#
        .to_string();
    }

    let mut bridge_stream_setup = String::new();

    if usage.bridge_stream {
        bridge_stream_setup = r#"mountBridgeStreams(document);
document.addEventListener("insular:render", (event) => {
  mountBridgeStreams(event.target);
});
"#
        .to_string();
    }

    format!(
        r#"{scope_registry}const saltRegistry = {{
  actions: {{
{actions}
  }},
  modifiers: {{
{modifiers}
  }},
  matches
}};
mount(document, saltRegistry);
document.addEventListener("insular:render", (event) => {{
  mount(event.target, saltRegistry);
}});
{bridge_links_setup}
{bridge_stream_setup}"#,
        actions = actions.join(",\n"),
        modifiers = modifiers.join(",\n")
    )
}

fn action_to_identifier(name: &str) -> String {
    match name {
        "add-class" => "addClass".to_string(),
        "remove-class" => "removeClass".to_string(),
        "set-attr" => "setAttr".to_string(),
        "set-url" => "setUrl".to_string(),
        "toggle-exclusive" => "toggleExclusive".to_string(),
        "get-component" => "getComponent".to_string(),
        "post-component" => "postComponent".to_string(),
        "put-component" => "putComponent".to_string(),
        _ => name.to_string(),
    }
}

fn scope_to_identifier(name: &str) -> String {
    let mut chars = name.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    format!(
        "resolve{}",
        first.into_iter().chain(chars).collect::<String>()
    )
}

pub(super) fn modifier_to_identifier(name: &str) -> String {
    match name {
        "prevent-default" => "preventDefault".to_string(),
        "stop-propagation" => "stopPropagation".to_string(),
        "stop-immediate-propagation" => "stopImmediatePropagation".to_string(),
        _ => name.to_string(),
    }
}
