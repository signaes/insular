use super::*;

fn usage_with_action() -> SaltUsage {
    SaltUsage {
        actions: BTreeSet::from(["toggle".to_string()]),
        ..SaltUsage::default()
    }
}

#[test]
fn collect_usage_from_nodes_finds_actions_modifiers_scopes_and_bridges() {
    let salt = mrk::Node::Element(mrk::Element {
        name: std::borrow::Cow::Borrowed("button").into(),
        attributes: vec![
            mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-salt-click")).value(
                r#"{"m":["prevent-default"],"a":["send",{"_salt_scope":{"kind":"parent"}}]}"#,
            ),
        ],
        children: vec![],
    });
    let link = mrk::Node::Element(mrk::Element {
        name: std::borrow::Cow::Borrowed("a").into(),
        attributes: vec![
            mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-bridge-link")).value("{}"),
        ],
        children: vec![],
    });
    let stream = mrk::Node::Element(mrk::Element {
        name: std::borrow::Cow::Borrowed("div").into(),
        attributes: vec![
            mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-bridge-stream"))
                .value("/events"),
        ],
        children: vec![],
    });
    let container = mrk::Node::Element(mrk::Element {
        name: std::borrow::Cow::Borrowed("div").into(),
        attributes: vec![],
        children: vec![salt, link, stream],
    });

    let usage = collect_usage_from_nodes(&[container]);

    assert_eq!(usage.actions, BTreeSet::from(["send".to_string()]));
    assert_eq!(
        usage.modifiers,
        BTreeSet::from(["prevent-default".to_string()])
    );
    assert_eq!(usage.scopes, BTreeSet::from(["parent".to_string()]));
    assert!(usage.bridge_links);
    assert!(usage.bridge_stream);
}

#[test]
fn collect_usage_from_nodes_finds_bridge_form() {
    let nodes = vec![mrk::Node::Element(mrk::Element {
        name: std::borrow::Cow::Borrowed("form").into(),
        attributes: vec![
            mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-bridge-form")).value("{}"),
        ],
        children: vec![],
    })];

    assert!(collect_usage_from_nodes(&nodes).bridge_links);
}

#[test]
fn bundle_name_is_deterministic_for_the_same_usage() {
    let mut reordered = SaltUsage {
        actions: BTreeSet::from(["toggle".to_string(), "show".to_string()]),
        modifiers: BTreeSet::from(["prevent-default".to_string()]),
        scopes: BTreeSet::from(["parent".to_string()]),
        bridge_links: true,
        bridge_stream: true,
    };
    reordered.actions = ["show".to_string(), "toggle".to_string()]
        .into_iter()
        .collect();

    let name = bundle_name(&reordered);
    assert_eq!(name, bundle_name(&reordered));
    assert!(name.starts_with("salt-"));
    assert!(name.ends_with(".js"));
    assert_eq!(name, format!("salt-{}.js", reordered.hash()));
}

#[test]
fn empty_usage_yields_empty_bundle_and_no_script_tag() {
    let empty = SaltUsage::default();
    assert!(generate_bundle(&empty).is_empty());

    let nodes = vec![mrk::Node::Element(
        mrk::el("body").set_children(vec![mrk::Node::from("hi")]),
    )];
    let injected = inject_salt_script_nodes(&nodes, &empty, "/salt-empty.js");
    assert_eq!(injected, nodes);
    assert!(!crate::render_nodes(&injected).contains("<script"));
}

#[test]
fn node_injection_appends_script_at_body_end() {
    let head = mrk::el("head").set_children(vec![mrk::Node::Element(
        mrk::el("title").set_children(vec![mrk::Node::from("t")]),
    )]);
    let body = mrk::el("body").set_children(vec![mrk::Node::Element(
        mrk::el("p").set_children(vec![mrk::Node::from("hi")]),
    )]);
    let nodes =
        vec![mrk::Node::Element(mrk::el("html").set_children(vec![
            mrk::Node::Element(head),
            mrk::Node::Element(body),
        ]))];

    let injected = inject_salt_script_nodes(&nodes, &usage_with_action(), "/salt-abc.js");

    assert_eq!(
        crate::render_nodes(&injected),
        r#"<html><head><title>t</title></head><body><p>hi</p><script type="module" src="/salt-abc.js"></script></body></html>"#
    );
}

#[test]
fn node_injection_appends_to_top_level_without_body() {
    let nodes = vec![
        mrk::Node::from("lead"),
        mrk::Node::Element(mrk::el("p").set_children(vec![mrk::Node::from("hi")])),
    ];

    let injected = inject_salt_script_nodes(&nodes, &usage_with_action(), "/salt.js");

    assert_eq!(
        crate::render_nodes(&injected),
        r#"lead<p>hi</p><script type="module" src="/salt.js"></script>"#
    );
}
