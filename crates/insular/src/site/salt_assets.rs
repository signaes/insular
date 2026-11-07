//! Build-time generation of the salt client bundle.
//!
//! Salt is a lightweight client-only interactivity layer. The build scans each
//! rendered page for `data-insular-salt-*` attributes, collects the actions and
//! modifiers that are actually used, and emits one or more tree-shaken
//! `salt-<hash>.js` bundles. Pages with identical usage share a bundle; pages
//! without salt do not load any salt code.

use std::collections::{BTreeMap, BTreeSet};

use insular_core::Value;

/// Usage of salt features extracted from a rendered page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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

/// Scan rendered HTML for `data-insular-salt-*` attributes and `:bridge`
/// bindings, collecting the client features that must be included in the salt
/// bundle.
pub fn collect_usage(html: &str) -> SaltUsage {
    let mut usage = SaltUsage::default();
    let prefix = "data-insular-salt-";
    let mut start = 0;

    while let Some(pos) = html[start..].find(prefix) {
        let attr_start = start + pos;
        let value_start = attr_start + html[attr_start..].find('=').unwrap_or(0);
        let after_eq = value_start + 1;
        let quote = html[after_eq..].chars().next();

        if let Some(quote) = quote {
            let value_inner_start = after_eq + 1;
            if let Some(end) = html[value_inner_start..].find(quote) {
                let value = decode_html_entities(&html[value_inner_start..value_inner_start + end]);
                if let Ok(Value::Map(obj)) = insular_core::json::decode(&value) {
                    collect_usage_from_object(&obj, &mut usage);
                }
                start = value_inner_start + end + 1;
                continue;
            }
        }

        start = after_eq;
    }

    if html.contains("data-insular-bridge-link") || html.contains("data-insular-bridge-form") {
        usage.bridge_links = true;
    }

    if html.contains("data-insular-bridge-stream") {
        usage.bridge_stream = true;
    }

    usage
}

/// Collect salt usage from a rendered `mrk::Node` tree.
pub fn collect_usage_from_nodes(nodes: &[mrk::Node]) -> SaltUsage {
    let mut usage = SaltUsage::default();
    for node in nodes {
        collect_usage_from_node(node, &mut usage);
    }
    usage
}

fn collect_usage_from_node(node: &mrk::Node, usage: &mut SaltUsage) {
    let mrk::Node::Element(el) = node else {
        return;
    };

    for attr in &el.attributes {
        if attr.key.starts_with("data-insular-salt-") {
            if let mrk::AttributeType::KeyValue(_, value) = &attr.attr {
                if let Ok(Value::Map(obj)) = insular_core::json::decode(value) {
                    collect_usage_from_object(&obj, usage);
                }
            }
        }

        if attr.key == "data-insular-bridge-link" || attr.key == "data-insular-bridge-form" {
            usage.bridge_links = true;
        }

        if attr.key == "data-insular-bridge-stream" {
            usage.bridge_stream = true;
        }
    }

    for child in &el.children {
        collect_usage_from_node(child, usage);
    }
}

fn collect_usage_from_object(obj: &BTreeMap<String, Value>, usage: &mut SaltUsage) {
    if let Some(Value::List(m)) = obj.get("m") {
        for modifier in m.iter().filter_map(|v| {
            if let Value::Str(s) = v {
                Some(s.as_ref())
            } else {
                None
            }
        }) {
            usage.modifiers.insert(modifier.to_string());
        }
    }
    if let Some(Value::List(a)) = obj.get("a") {
        if let Some(Value::Str(first)) = a.first() {
            usage.actions.insert(first.to_string());
        }
        for arg in a.iter().skip(1) {
            collect_arg_usage(arg, usage);
        }
    }
}

fn collect_arg_usage(arg: &Value, usage: &mut SaltUsage) {
    let Value::Map(obj) = arg else {
        return;
    };

    let Some(Value::Map(scope)) = obj.get("_salt_scope") else {
        return;
    };

    if let Some(Value::Str(kind)) = scope.get("kind") {
        usage.scopes.insert(kind.to_string());
    }
}

/// Generate a single ESM bundle containing only the used salt features.
pub fn generate_bundle(usage: &SaltUsage) -> String {
    let mut parts = Vec::new();

    // Core always needs the keyboard filter matcher.
    parts.push(include_salt_module("filters/keyboard.js"));
    parts.push(include_salt_module("core.js"));

    if !usage.actions.is_empty() || usage.bridge_links {
        parts.push(include_salt_module("targets.js"));
    }

    const BRIDGE_ACTIONS: &[&str] = &[
        "get",
        "post",
        "request",
        "get-component",
        "post-component",
        "put-component",
    ];
    if usage
        .actions
        .iter()
        .any(|a| BRIDGE_ACTIONS.contains(&a.as_str()))
        || usage.bridge_links
    {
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

/// Return the file name for the salt bundle that serves the given usage.
pub fn bundle_name(usage: &SaltUsage) -> String {
    format!("salt-{}.js", usage.hash())
}

/// Inject a `<script type="module" src="<src>"></script>` tag before
/// `</body>` when the page uses salt.
pub fn inject_salt_script(html: &str, src: &str) -> String {
    let tag = format!(r#"<script type="module" src="{src}"></script>"#);
    let body_lower = html.to_ascii_lowercase();
    if let Some(pos) = body_lower.find("</body>") {
        let mut result = html.to_string();
        result.insert_str(pos, &tag);
        result
    } else {
        format!("{html}{tag}")
    }
}

fn decode_html_entities(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();

    while let Some(ch) = chars.next() {
        if ch == '&' {
            let mut entity = String::new();
            for next in chars.by_ref() {
                if next == ';' {
                    break;
                }
                entity.push(next);
            }
            match entity.as_str() {
                "quot" => out.push('"'),
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "#39" | "apos" => out.push('\''),
                _ => {
                    out.push('&');
                    out.push_str(&entity);
                    out.push(';');
                }
            }
        } else {
            out.push(ch);
        }
    }

    out
}

fn include_salt_module(relative_path: &str) -> String {
    let content = match relative_path {
        "core.js" => include_str!("../../../../js/salt/dist/core.js"),
        "filters/keyboard.js" => include_str!("../../../../js/salt/dist/filters/keyboard.js"),
        "targets.js" => include_str!("../../../../js/salt/dist/targets.js"),
        "actions/toggle.js" => include_str!("../../../../js/salt/dist/actions/toggle.js"),
        "actions/show.js" => include_str!("../../../../js/salt/dist/actions/show.js"),
        "actions/hide.js" => include_str!("../../../../js/salt/dist/actions/hide.js"),
        "actions/add-class.js" => include_str!("../../../../js/salt/dist/actions/add-class.js"),
        "actions/remove-class.js" => {
            include_str!("../../../../js/salt/dist/actions/remove-class.js")
        }
        "actions/send.js" => include_str!("../../../../js/salt/dist/actions/send.js"),
        "actions/get.js" => include_str!("../../../../js/salt/dist/actions/get.js"),
        "actions/post.js" => include_str!("../../../../js/salt/dist/actions/post.js"),
        "actions/request.js" => include_str!("../../../../js/salt/dist/actions/request.js"),
        "actions/get-component.js" => {
            include_str!("../../../../js/salt/dist/actions/get-component.js")
        }
        "actions/post-component.js" => {
            include_str!("../../../../js/salt/dist/actions/post-component.js")
        }
        "actions/put-component.js" => {
            include_str!("../../../../js/salt/dist/actions/put-component.js")
        }
        "bridge.js" => include_str!("../../../../js/salt/dist/bridge.js"),
        "bridge-links.js" => include_str!("../../../../js/salt/dist/bridge-links.js"),
        "bridge-stream.js" => include_str!("../../../../js/salt/dist/bridge-stream.js"),
        "view-transitions.js" => include_str!("../../../../js/salt/dist/view-transitions.js"),
        "modifiers/prevent-default.js" => {
            include_str!("../../../../js/salt/dist/modifiers/prevent-default.js")
        }
        "modifiers/stop-propagation.js" => {
            include_str!("../../../../js/salt/dist/modifiers/stop-propagation.js")
        }
        "modifiers/stop-immediate-propagation.js" => {
            include_str!("../../../../js/salt/dist/modifiers/stop-immediate-propagation.js")
        }
        "scopes.js" => include_str!("../../../../js/salt/dist/scopes.js"),
        "scopes/parent.js" => include_str!("../../../../js/salt/dist/scopes/parent.js"),
        "scopes/closest.js" => include_str!("../../../../js/salt/dist/scopes/closest.js"),
        "scopes/children.js" => include_str!("../../../../js/salt/dist/scopes/children.js"),
        "scopes/siblings.js" => include_str!("../../../../js/salt/dist/scopes/siblings.js"),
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

            if let Some(rest) = trimmed.strip_prefix("export ") {
                if rest.starts_with('{') {
                    return None;
                }
                return Some(format!("{leading_spaces}{rest}"));
            }

            Some(line.to_string())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Stable 64-bit FNV-1a hasher.
///
/// This is used instead of the standard library hasher so that salt bundle
/// names stay identical across Rust toolchain versions, keeping builds
/// byte-reproducible.
struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;

    fn new() -> Self {
        Self {
            state: Self::OFFSET_BASIS,
        }
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(Self::PRIME);
        }
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

fn registry_and_mount(usage: &SaltUsage) -> String {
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

fn modifier_to_identifier(name: &str) -> String {
    match name {
        "prevent-default" => "preventDefault".to_string(),
        "stop-propagation" => "stopPropagation".to_string(),
        "stop-immediate-propagation" => "stopImmediatePropagation".to_string(),
        _ => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_usage_finds_action_and_modifier() {
        let html = r#"<button data-insular-salt-click='{"m":["prevent-default"],"f":[],"a":["toggle",".menu","open"]}'>x</button>"#;
        let usage = collect_usage(html);

        assert_eq!(usage.actions, BTreeSet::from(["toggle".to_string()]));
        assert_eq!(
            usage.modifiers,
            BTreeSet::from(["prevent-default".to_string()])
        );
    }

    #[test]
    fn collect_usage_from_nodes_finds_action_and_modifier() {
        let nodes = vec![mrk::Node::Element(mrk::Element {
            name: std::borrow::Cow::Borrowed("button"),
            attributes: vec![
                mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-salt-click"))
                    .value(r#"{"m":["prevent-default"],"f":[],"a":["toggle",".menu","open"]}"#),
            ],
            children: vec![],
        })];

        let usage = collect_usage_from_nodes(&nodes);

        assert_eq!(usage.actions, BTreeSet::from(["toggle".to_string()]));
        assert_eq!(
            usage.modifiers,
            BTreeSet::from(["prevent-default".to_string()])
        );
    }

    #[test]
    fn collect_usage_returns_empty_when_no_salt() {
        let usage = collect_usage("<p>hello</p>");
        assert!(usage.is_empty());
    }

    #[test]
    fn generate_bundle_includes_used_features() {
        let usage = SaltUsage {
            actions: BTreeSet::from(["toggle".to_string()]),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };
        let bundle = generate_bundle(&usage);

        assert!(bundle.contains("function toggle("));
        assert!(!bundle.contains("function send("));
    }

    #[test]
    fn generate_bundle_includes_bridge_when_used() {
        let usage = SaltUsage {
            actions: BTreeSet::from(["get".to_string()]),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };
        let bundle = generate_bundle(&usage);

        assert!(bundle.contains("function bridgeRequest("));
        assert!(bundle.contains("function withViewTransition("));
        assert!(bundle.contains("function get("));
        assert!(!bundle.contains("function post("));
    }

    #[test]
    fn collect_usage_finds_bridge_actions() {
        let html = r##"<button data-insular-salt-click='{"m":[],"f":[],"a":["get","/url","#target"]}'>x</button>"##;
        let usage = collect_usage(html);

        assert_eq!(usage.actions, BTreeSet::from(["get".to_string()]));
    }

    #[test]
    fn collect_usage_detects_bridge_link_attributes() {
        let html = r#"<a href="/about" data-insular-bridge-link="{}">About</a>"#;
        let usage = collect_usage(html);

        assert!(usage.bridge_links);
        assert!(usage.actions.is_empty());
    }

    #[test]
    fn collect_usage_detects_bridge_form_attributes() {
        let html = r#"<form action="/search" data-insular-bridge-form="{}"></form>"#;
        let usage = collect_usage(html);

        assert!(usage.bridge_links);
    }

    #[test]
    fn generate_bundle_includes_bridge_links_when_flag_is_set() {
        let usage = SaltUsage {
            actions: BTreeSet::new(),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: true,
            bridge_stream: false,
        };
        let bundle = generate_bundle(&usage);

        assert!(bundle.contains("function mountBridgeLinks("));
        assert!(bundle.contains("function bridgeRequest("));
        assert!(bundle.contains("mountBridgeLinks(document)"));
    }

    #[test]
    fn inject_salt_script_places_tag_before_closing_body() {
        let html = "<html><body><p>hi</p></body></html>";
        let out = inject_salt_script(html, "/salt-abc.js");
        assert!(out.contains(r#"<script type="module" src="/salt-abc.js"></script></body>"#));
    }

    #[test]
    fn usage_hash_is_deterministic() {
        let a = SaltUsage {
            actions: BTreeSet::from(["toggle".to_string(), "show".to_string()]),
            modifiers: BTreeSet::from(["prevent-default".to_string()]),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };
        let b = SaltUsage {
            actions: BTreeSet::from(["show".to_string(), "toggle".to_string()]),
            modifiers: BTreeSet::from(["prevent-default".to_string()]),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };

        assert_eq!(a.hash(), b.hash());
    }

    #[test]
    fn bundle_name_contains_hash() {
        let usage = SaltUsage {
            actions: BTreeSet::from(["toggle".to_string()]),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };

        assert!(bundle_name(&usage).starts_with("salt-"));
        assert!(bundle_name(&usage).ends_with(".js"));
    }

    #[test]
    fn generated_bundle_parses_as_javascript() {
        let usage = SaltUsage {
            actions: BTreeSet::from([
                "toggle".to_string(),
                "show".to_string(),
                "hide".to_string(),
                "add-class".to_string(),
                "remove-class".to_string(),
                "send".to_string(),
            ]),
            modifiers: BTreeSet::from([
                "prevent-default".to_string(),
                "stop-propagation".to_string(),
                "stop-immediate-propagation".to_string(),
            ]),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };
        let bundle = generate_bundle(&usage);

        let allocator = oxc_allocator::Allocator::default();
        let parsed =
            oxc_parser::Parser::new(&allocator, &bundle, oxc_span::SourceType::mjs()).parse();

        assert!(
            parsed.errors.is_empty(),
            "generated salt bundle has parse errors: {:?}",
            parsed.errors
        );
    }

    #[test]
    fn generated_bundle_runs_in_deno() {
        let deno = std::env::var_os("HOME")
            .map(|home| std::path::PathBuf::from(home).join(".deno/bin/deno"))
            .filter(|p| p.is_file());
        let deno = deno.or_else(|| {
            std::process::Command::new("which")
                .arg("deno")
                .output()
                .ok()
                .filter(|out| out.status.success())
                .and_then(|out| {
                    String::from_utf8(out.stdout)
                        .ok()
                        .map(|s| std::path::PathBuf::from(s.trim()))
                })
        });
        let Some(deno) = deno else {
            eprintln!("skipping generated_bundle_runs_in_deno: deno not found");
            return;
        };

        let usage = SaltUsage {
            actions: BTreeSet::from(["toggle".to_string()]),
            modifiers: BTreeSet::from(["prevent-default".to_string()]),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };
        let bundle = generate_bundle(&usage);

        let tmp =
            std::env::temp_dir().join(format!("insular-salt-bundle-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let bundle_path = tmp.join("salt-bundle.js");
        std::fs::write(&bundle_path, &bundle).unwrap();

        let wrapper = tmp.join("run.js");
        std::fs::write(
            &wrapper,
            format!(
                r#"
class MockElement {{
  constructor(tag) {{ this.tagName = tag; this._attrs = new Map(); this._listeners = new Map(); }}
  getAttribute(n) {{ return this._attrs.get(n) ?? null; }}
  setAttribute(n, v) {{ this._attrs.set(n, v); }}
  getAttributeNames() {{ return Array.from(this._attrs.keys()); }}
  hasAttribute(n) {{ return this._attrs.has(n); }}
  addEventListener(type, handler) {{
    const list = this._listeners.get(type) ?? [];
    list.push(handler);
    this._listeners.set(type, list);
  }}
  removeEventListener(type, handler) {{
    const list = this._listeners.get(type) ?? [];
    const idx = list.indexOf(handler);
    if (idx >= 0) list.splice(idx, 1);
  }}
  querySelectorAll() {{ return []; }}
  get classList() {{ return {{ toggle() {{}}, add() {{}}, remove() {{}} }}; }}
}}
class MockDocument {{
  body = new MockElement('body');
  addEventListener(type, handler) {{
    const list = this._listeners.get(type) ?? [];
    list.push(handler);
    this._listeners.set(type, list);
  }}
  removeEventListener(type, handler) {{
    const list = this._listeners.get(type) ?? [];
    const idx = list.indexOf(handler);
    if (idx >= 0) list.splice(idx, 1);
  }}
  querySelectorAll() {{ return []; }}
}}
MockDocument.prototype._listeners = new Map();
globalThis.document = new MockDocument();
globalThis.CustomEvent = class {{
  constructor(type, init = {{}}) {{ this.type = type; this.detail = init.detail; this.bubbles = init.bubbles ?? false; this.cancelable = init.cancelable ?? false; }}
}};
await import("{}");
console.log("salt-bundle-ok");
"#,
                bundle_path.to_string_lossy().replace('\\', "\\\\")
            ),
        )
        .unwrap();

        let output = std::process::Command::new(&deno)
            .arg("run")
            .arg("--allow-read")
            .arg(&wrapper)
            .output()
            .expect("failed to run deno");

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "deno failed to run generated salt bundle.\nstdout: {stdout}\nstderr: {stderr}"
        );
        assert!(
            stdout.contains("salt-bundle-ok"),
            "expected salt bundle to mount successfully.\nstdout: {stdout}\nstderr: {stderr}"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn generated_bundle_with_scope_runs_in_deno() {
        let deno = std::env::var_os("HOME")
            .map(|home| std::path::PathBuf::from(home).join(".deno/bin/deno"))
            .filter(|p| p.is_file());
        let deno = deno.or_else(|| {
            std::process::Command::new("which")
                .arg("deno")
                .output()
                .ok()
                .filter(|out| out.status.success())
                .and_then(|out| {
                    String::from_utf8(out.stdout)
                        .ok()
                        .map(|s| std::path::PathBuf::from(s.trim()))
                })
        });
        let Some(deno) = deno else {
            eprintln!("skipping generated_bundle_with_scope_runs_in_deno: deno not found");
            return;
        };

        let usage = SaltUsage {
            actions: BTreeSet::from(["toggle".to_string()]),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::from(["parent".to_string(), "siblings".to_string()]),
            bridge_links: false,
            bridge_stream: false,
        };
        let bundle = generate_bundle(&usage);

        // The two scope modules must not collide when concatenated: each
        // resolver should keep its unique identifier and be registered by kind.
        assert!(bundle.contains("function resolveParent("));
        assert!(bundle.contains("function resolveSiblings("));
        assert!(bundle.contains(
            "__insularScopeRegistry = {\n  parent: resolveParent,\n  siblings: resolveSiblings\n}"
        ));

        let tmp = std::env::temp_dir().join(format!(
            "insular-salt-scope-bundle-run-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let bundle_path = tmp.join("salt-scope-bundle.js");
        std::fs::write(&bundle_path, &bundle).unwrap();

        let wrapper = tmp.join("run.js");
        std::fs::write(
            &wrapper,
            format!(
                r#"
class MockElement {{
  constructor(tag) {{ this.tagName = tag; this._attrs = new Map(); this._listeners = new Map(); this.parentElement = null; this.children = []; }}
  getAttribute(n) {{ return this._attrs.get(n) ?? null; }}
  setAttribute(n, v) {{ this._attrs.set(n, v); }}
  getAttributeNames() {{ return Array.from(this._attrs.keys()); }}
  hasAttribute(n) {{ return this._attrs.has(n); }}
  addEventListener(type, handler) {{
    const list = this._listeners.get(type) ?? [];
    list.push(handler);
    this._listeners.set(type, list);
  }}
  removeEventListener(type, handler) {{
    const list = this._listeners.get(type) ?? [];
    const idx = list.indexOf(handler);
    if (idx >= 0) list.splice(idx, 1);
  }}
  querySelectorAll() {{ return []; }}
  matches() {{ return false; }}
  get classList() {{ return {{ toggle() {{}}, add() {{}}, remove() {{}} }}; }}
}}
class MockDocument {{
  body = new MockElement('body');
  addEventListener(type, handler) {{
    const list = this._listeners.get(type) ?? [];
    list.push(handler);
    this._listeners.set(type, list);
  }}
  removeEventListener(type, handler) {{
    const list = this._listeners.get(type) ?? [];
    const idx = list.indexOf(handler);
    if (idx >= 0) list.splice(idx, 1);
  }}
  querySelectorAll() {{ return []; }}
}}
MockDocument.prototype._listeners = new Map();
globalThis.document = new MockDocument();
globalThis.Element = MockElement;
globalThis.CustomEvent = class {{
  constructor(type, init = {{}}) {{ this.type = type; this.detail = init.detail; this.bubbles = init.bubbles ?? false; this.cancelable = init.cancelable ?? false; }}
}};
await import("{}");
console.log("salt-scope-bundle-ok");
console.log("registry-keys:" + Object.keys(globalThis.__insularScopeRegistry).join(","));
"#,
                bundle_path.to_string_lossy().replace('\\', "\\\\")
            ),
        )
        .unwrap();

        let output = std::process::Command::new(&deno)
            .arg("run")
            .arg("--allow-read")
            .arg(&wrapper)
            .output()
            .expect("failed to run deno");

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "deno failed to run generated salt scope bundle.\nstdout: {stdout}\nstderr: {stderr}"
        );
        assert!(
            stdout.contains("salt-scope-bundle-ok"),
            "expected salt scope bundle to mount successfully.\nstdout: {stdout}\nstderr: {stderr}"
        );
        assert!(
            stdout.contains("registry-keys:parent,siblings"),
            "expected scope registry to contain parent and siblings.\nstdout: {stdout}\nstderr: {stderr}"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn collect_usage_detects_bridge_stream_attribute() {
        let html = r#"<div data-insular-bridge-stream="/events"></div>"#;
        let usage = collect_usage(html);

        assert!(usage.bridge_stream);
        assert!(usage.actions.is_empty());
    }

    #[test]
    fn generate_bundle_includes_bridge_stream_when_flag_is_set() {
        let usage = SaltUsage {
            actions: BTreeSet::new(),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: true,
        };
        let bundle = generate_bundle(&usage);

        assert!(bundle.contains("function mountBridgeStreams("));
        assert!(bundle.contains("mountBridgeStreams(document)"));
    }

    #[test]
    fn bridge_stream_bundle_does_not_include_bridge_links() {
        let usage = SaltUsage {
            actions: BTreeSet::new(),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: true,
        };
        let bundle = generate_bundle(&usage);

        assert!(!bundle.contains("function mountBridgeLinks("));
    }
}
