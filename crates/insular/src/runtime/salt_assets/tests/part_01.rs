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
        name: std::borrow::Cow::Borrowed("button").into(),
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
fn collect_usage_finds_set_attr_and_its_scope() {
    let html = r#"<button data-insular-salt-click='{"m":[],"f":[],"a":["set-attr",{"_salt_scope":{"kind":"closest","selector":".item"}},"aria-expanded","true","false"]}'>x</button>"#;
    let usage = collect_usage(html);

    assert_eq!(usage.actions, BTreeSet::from(["set-attr".to_string()]));
    assert_eq!(usage.scopes, BTreeSet::from(["closest".to_string()]));
}

#[test]
fn generate_bundle_includes_set_attr_only_when_used() {
    let usage = SaltUsage {
        actions: BTreeSet::from(["set-attr".to_string()]),
        modifiers: BTreeSet::new(),
        scopes: BTreeSet::from(["closest".to_string()]),
        bridge_links: false,
        bridge_stream: false,
    };
    let bundle = generate_bundle(&usage);

    assert!(bundle.contains("function setAttr("));
    assert!(bundle.contains("\"set-attr\": setAttr"));
    assert!(!bundle.contains("function toggle("));

    let toggle_only = generate_bundle(&SaltUsage {
        actions: BTreeSet::from(["toggle".to_string()]),
        ..SaltUsage::default()
    });
    assert!(!toggle_only.contains("setAttr"));
}

#[test]
fn collect_usage_finds_set_url_and_its_scope() {
    let html = r#"<a href="?product=desk" data-insular-salt-click='{"m":[],"f":[],"a":["set-url",{"_salt_scope":{"kind":"closest","selector":".card"}},"href","replace"]}'>x</a>"#;
    let usage = collect_usage(html);

    assert_eq!(usage.actions, BTreeSet::from(["set-url".to_string()]));
    assert_eq!(usage.scopes, BTreeSet::from(["closest".to_string()]));
}

#[test]
fn generate_bundle_includes_set_url_only_when_used() {
    let usage = SaltUsage {
        actions: BTreeSet::from(["set-url".to_string()]),
        modifiers: BTreeSet::new(),
        scopes: BTreeSet::from(["closest".to_string()]),
        bridge_links: false,
        bridge_stream: false,
    };
    let bundle = generate_bundle(&usage);

    assert!(bundle.contains("function setUrl("));
    assert!(bundle.contains("\"set-url\": setUrl"));
    assert!(!bundle.contains("function toggle("));

    let toggle_only = generate_bundle(&SaltUsage {
        actions: BTreeSet::from(["toggle".to_string()]),
        ..SaltUsage::default()
    });
    assert!(!toggle_only.contains("setUrl"));
}

#[test]
fn collect_usage_finds_toggle_exclusive_and_its_scope() {
    let html = r#"<button data-insular-salt-click='{"m":[],"f":[],"a":["toggle-exclusive",".item",{"_salt_scope":{"kind":"closest","selector":".item"}},"item--open"]}'>x</button>"#;
    let usage = collect_usage(html);

    assert_eq!(
        usage.actions,
        BTreeSet::from(["toggle-exclusive".to_string()])
    );
    assert_eq!(usage.scopes, BTreeSet::from(["closest".to_string()]));
}

#[test]
fn generate_bundle_includes_toggle_exclusive_only_when_used() {
    let usage = SaltUsage {
        actions: BTreeSet::from(["toggle-exclusive".to_string()]),
        modifiers: BTreeSet::new(),
        scopes: BTreeSet::from(["closest".to_string()]),
        bridge_links: false,
        bridge_stream: false,
    };
    let bundle = generate_bundle(&usage);

    assert!(bundle.contains("function toggleExclusive("));
    assert!(bundle.contains("function resolveClosest("));
    assert!(bundle.contains("\"toggle-exclusive\": toggleExclusive"));
    assert!(!bundle.contains("function toggle("));
    assert!(!bundle.contains("function resolveParent("));

    let toggle_only = generate_bundle(&SaltUsage {
        actions: BTreeSet::from(["toggle".to_string()]),
        ..SaltUsage::default()
    });
    assert!(!toggle_only.contains("toggleExclusive"));
    assert!(!toggle_only.contains("resolveClosest"));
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
    assert!(!bundle.contains("function mountBridgeLinks("));
    assert!(!bundle.contains("popstate"));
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
    assert!(bundle.contains("popstate"));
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
