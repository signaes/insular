use super::*;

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

#[test]
fn usage_hash_includes_scopes_and_bridge_stream() {
    let usage = SaltUsage {
        actions: BTreeSet::new(),
        modifiers: BTreeSet::new(),
        scopes: BTreeSet::from(["parent".to_string()]),
        bridge_links: false,
        bridge_stream: true,
    };
    assert_eq!(usage.hash().len(), 16);
    assert_ne!(usage.hash(), SaltUsage::default().hash());
}

#[test]
fn collect_usage_handles_malformed_attributes_and_scope_args() {
    assert!(collect_usage("data-insular-salt-click=").is_empty());
    assert!(collect_usage("data-insular-salt-click=\"unclosed").is_empty());
    assert!(collect_usage("<div").is_empty());

    let html = r#"<button data-insular-salt-click='{"m":[1,"prevent-default"],"a":["send",{"x":1},{"_salt_scope":{"kind":"parent"}}]}'>x</button>"#;
    let usage = collect_usage(html);
    assert!(usage.modifiers.contains("prevent-default"));
    assert!(usage.scopes.contains("parent"));

    let html = r#"<button data-insular-salt-click='{"m":["prevent"]}'>x</button>"#;
    let usage = collect_usage(html);
    assert!(usage.actions.is_empty());

    let html = r#"<button data-insular-salt-click='{"a":["toggle"]}'>x</button>"#;
    let usage = collect_usage(html);
    assert!(usage.actions.contains("toggle"));
}

#[test]
fn collect_usage_ignores_salt_bindings_inside_islands() {
    let html = r##"<div data-insular-island="x" data-insular-salt-click='{"a":["island-root"]}'><button data-insular-salt-click='{"a":["toggle"]}'></button><button data-insular-salt-click='{"m":[],"f":[],"a":["inside-html"]}'></button><a data-insular-bridge-link='{"target":"#a","swap":"innerHTML","history":"push"}'>link</a><div data-insular-bridge-stream="/s"></div></div><button data-insular-salt-click='{"a":["outside"]}'></button>"##;
    let usage = collect_usage(html);

    assert!(usage.actions.contains("outside"));
    assert!(usage.actions.contains("inside-html"));
    assert!(!usage.actions.contains("island-root"));
    assert!(!usage.actions.contains("toggle"));
    assert!(usage.bridge_links);
    assert!(usage.bridge_stream);

    let full = r#"<!DOCTYPE html><html><body><button data-insular-salt-click='{"a":["toggle"]}'>x</button></body></html>"#;
    assert!(collect_usage(full).actions.contains("toggle"));
}

#[test]
fn collect_usage_from_nodes_handles_bridge_stream_and_invalid_salt_attrs() {
    let nodes = vec![mrk::Node::Element(mrk::Element {
        name: std::borrow::Cow::Borrowed("div").into(),
        attributes: vec![
            mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-bridge-stream"))
                .value("/events"),
            mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-salt-click")),
            mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-salt-other"))
                .value("{bad"),
        ],
        children: vec![],
    })];
    let usage = collect_usage_from_nodes(&nodes);
    assert!(usage.bridge_stream);
    assert!(usage.actions.is_empty());
}

#[test]
fn inject_salt_script_appends_without_body() {
    assert_eq!(
        inject_salt_script("<p>x</p>", "/salt.js"),
        "<p>x</p><script type=\"module\" src=\"/salt.js\"></script>"
    );
}

#[test]
fn generate_bundle_covers_bridge_actions_scopes_modifiers_and_unknowns() {
    let usage = SaltUsage {
        actions: BTreeSet::from([
            "get-component".to_string(),
            "post-component".to_string(),
            "put-component".to_string(),
            "custom".to_string(),
        ]),
        modifiers: BTreeSet::from(["custom-mod".to_string(), "stop-propagation".to_string()]),
        scopes: BTreeSet::from(["siblings".to_string()]),
        bridge_links: false,
        bridge_stream: false,
    };
    let bundle = generate_bundle(&usage);
    assert!(bundle.contains("getComponent"));
    assert!(bundle.contains("postComponent"));
    assert!(bundle.contains("putComponent"));
    assert!(!bundle.contains("custom-mod"));
    assert!(!bundle.contains("\"custom\":"));
    assert!(bundle.contains("resolveSiblings"));
    assert_eq!(
        super::super::bundle::include_salt_module("actions/custom.js"),
        ""
    );
    assert_eq!(
        super::super::mount::modifier_to_identifier("custom-mod"),
        "custom-mod"
    );
}
