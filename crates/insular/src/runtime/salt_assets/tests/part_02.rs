use super::*;

#[test]
fn generated_bundle_parses_as_javascript() {
    let usage = SaltUsage {
        actions: BTreeSet::from([
            "toggle".to_string(),
            "show".to_string(),
            "hide".to_string(),
            "add-class".to_string(),
            "remove-class".to_string(),
            "set-attr".to_string(),
            "set-url".to_string(),
            "toggle-exclusive".to_string(),
            "send".to_string(),
        ]),
        modifiers: BTreeSet::from([
            "prevent-default".to_string(),
            "stop-propagation".to_string(),
            "stop-immediate-propagation".to_string(),
        ]),
        scopes: BTreeSet::from(["closest".to_string()]),
        bridge_links: false,
        bridge_stream: false,
    };
    let bundle = generate_bundle(&usage);

    let allocator = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&allocator, &bundle, oxc_span::SourceType::mjs()).parse();

    assert!(
        parsed.diagnostics.is_empty(),
        "generated salt bundle has parse errors: {:?}",
        parsed.diagnostics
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

    let tmp = std::env::temp_dir().join(format!("insular-salt-bundle-run-{}", std::process::id()));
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
