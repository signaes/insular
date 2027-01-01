use super::*;

use std::collections::BTreeSet;

fn usage(features: &[MotionFeature]) -> MotionUsage {
    MotionUsage {
        features: features.iter().copied().collect(),
    }
}

#[test]
fn collect_usage_scans_rendered_html_for_configs_and_features() {
    let empty = collect_usage("<p>hi</p>");
    assert!(empty.is_empty());
    assert_eq!(collect_usage("<<bad"), MotionUsage::default());

    let html = r#"
        <div data-insular-motion='{"animate":{"opacity":1}}'></div>
        <div data-insular-motion></div>
        <div data-insular-motion="not-json"></div>
        <div data-insular-motion='{"exit":{"opacity":0},"whileHover":{"scale":1.1}}'></div>
        <div data-insular-motion='{"whileTap":{"scale":0.9}}'></div>
        <div data-insular-motion='{"whileFocus":{"rotate":2}}'></div>
        <div data-insular-motion='{"transition":{"type":"spring"}}'></div>
        <div data-insular-motion='{"transition":{"stiffness":120}}'></div>
        <div data-insular-motion='{"transition":{"damping":12}}'></div>
        <div data-insular-motion='{"transition":{"mass":2}}'></div>
        <div data-insular-motion='{"transition":{"duration":0.3}}'></div>
        <div data-insular-motion='{"pathDraw":{"from":0}}'></div>
        <div data-insular-motion='{"pathFollow":{"path":"M0 0"}}'></div>
        <div data-insular-motion='[1,2]'></div>
    "#;
    let parsed = collect_usage(html);
    assert_eq!(
        parsed.features,
        BTreeSet::from([
            MotionFeature::Tween,
            MotionFeature::Spring,
            MotionFeature::Gesture,
            MotionFeature::Presence,
            MotionFeature::Path,
        ])
    );
}

#[test]
fn collect_usage_handles_nodes_without_motion_attributes() {
    let nodes = vec![
        mrk::Node::Text("x".into()),
        mrk::Node::Element(mrk::el("div").set_children(vec![mrk::Node::Element(
            mrk::el("span").append_attrs(vec![
                mrk::attr("data-insular-motion").value(r#"{"initial":{"opacity":0}}"#),
            ]),
        )])),
    ];
    let usage = collect_usage_from_nodes(&nodes);
    assert!(usage.features.contains(&MotionFeature::Tween));
    assert!(!usage.features.contains(&MotionFeature::Spring));
}

#[test]
fn collect_usage_from_template_scans_props_and_nested_components() {
    let dir = std::env::temp_dir().join(format!(
        "insular-motion-template-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("card.html"),
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}" while-hover="{{ { scale: 1.1 } }}" exit="{{ { opacity: 0 } }}">x</motion>"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("page.html"),
        r#"<link rel="insular-import" href="./card.html"><link rel="insular-import" href="insular:motion"><card></card><motion transition="{{ { type: 'spring', stiffness: 120 } }}"></motion><motion transition="{{ { duration: 0.2 } }}"></motion><motion while-tap="{{ { scale: 0.9 } }}"></motion><motion while-focus="{{ { rotate: 2 } }}"></motion><motion transition="{{ dyn }}"></motion><motion as="path" path-draw="{{ { from: 0 } }}"></motion><motion path-follow="{{ { path: 'M0 0' } }}"></motion>"#,
    )
    .unwrap();
    let source = std::fs::read_to_string(dir.join("page.html")).unwrap();
    let template =
        insular_core::template::analyze::analyze(&source, &dir.join("page.html")).unwrap();
    let usage = collect_usage_from_template(&template);
    assert_eq!(
        usage.features,
        BTreeSet::from([
            MotionFeature::Tween,
            MotionFeature::Spring,
            MotionFeature::Gesture,
            MotionFeature::Presence,
            MotionFeature::Path,
        ])
    );

    let plain_source = r#"<link rel="insular-import" href="insular:motion"><motion transition="{{ { duration: 0.2 } }}"></motion><motion transition="{{ { type: 'tween' } }}"></motion>"#;
    let plain =
        insular_core::template::analyze::analyze(plain_source, &dir.join("plain.html")).unwrap();
    let plain_usage = collect_usage_from_template(&plain);
    assert_eq!(plain_usage.features, BTreeSet::from([MotionFeature::Tween]));

    let type_spring = r#"<link rel="insular-import" href="insular:motion"><motion transition="{{ { type: 'spring' } }}"></motion>"#;
    let spring_usage = collect_usage_from_template(
        &insular_core::template::analyze::analyze(type_spring, &dir.join("spring.html")).unwrap(),
    );
    assert!(spring_usage.features.contains(&MotionFeature::Spring));

    let no_motion =
        insular_core::template::analyze::analyze("<p>hi</p>", &dir.join("none.html")).unwrap();
    assert!(collect_usage_from_template(&no_motion).is_empty());

    std::fs::write(
        dir.join("slot-card.html"),
        "<section><slot></slot><slot name=\"footer\"></slot></section>",
    )
    .unwrap();
    let nested_source = r#"<link rel="insular-import" href="./slot-card.html"><link rel="insular-import" href="./card.html"><slot-card></slot-card><slot-card><p>default</p><template slot="footer"><card></card></template></slot-card><slot-card><template slot="footer"><card></card></template></slot-card><card></card><card></card>"#;
    let nested =
        insular_core::template::analyze::analyze(nested_source, &dir.join("nested.html")).unwrap();
    let nested_usage = collect_usage_from_template(&nested);
    assert!(nested_usage.features.contains(&MotionFeature::Tween));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn usage_names_hash_and_feature_strings_are_deterministic() {
    assert_eq!(MotionFeature::Tween.as_str(), "tween");
    assert_eq!(MotionFeature::Spring.as_str(), "spring");
    assert_eq!(MotionFeature::Gesture.as_str(), "gesture");
    assert_eq!(MotionFeature::Presence.as_str(), "presence");
    assert_eq!(MotionFeature::Path.as_str(), "path");
    assert!(usage(&[]).is_empty());
    assert_eq!(
        usage(&[MotionFeature::Tween, MotionFeature::Spring])
            .feature_names()
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["spring".to_string(), "tween".to_string()]
    );
    let first = usage(&[MotionFeature::Tween]).hash();
    let second = usage(&[MotionFeature::Tween]).hash();
    assert_eq!(first, second);
    assert_ne!(
        first,
        usage(&[MotionFeature::Tween, MotionFeature::Spring]).hash()
    );
    assert_eq!(
        bundle_name(&usage(&[MotionFeature::Tween])),
        format!("motion-{first}.js")
    );
}

#[test]
fn bundle_generation_includes_only_used_feature_modules() {
    assert_eq!(generate_bundle(&MotionUsage::default()), "");

    let tween = generate_bundle(&usage(&[MotionFeature::Tween]));
    assert!(tween.contains("function mountMotion"), "{tween}");
    assert!(tween.contains("mountMotion(document)"), "{tween}");
    assert!(!tween.contains("function springAnimate"), "{tween}");
    assert!(!tween.contains("function bindMotionGestures"), "{tween}");
    assert!(!tween.contains("function installMotionExitHook"), "{tween}");
    assert!(!tween.contains("function mountMotionPath"), "{tween}");
    assert!(!tween.contains("import"), "{tween}");
    assert!(!tween.contains("export"), "{tween}");

    let path = generate_bundle(&usage(&[MotionFeature::Tween, MotionFeature::Path]));
    assert!(path.contains("function mountMotionPath"), "{path}");
    assert!(!path.contains("function springAnimate"), "{path}");

    let full = generate_bundle(&usage(&[
        MotionFeature::Tween,
        MotionFeature::Spring,
        MotionFeature::Gesture,
        MotionFeature::Presence,
        MotionFeature::Path,
    ]));
    assert!(full.contains("function springAnimate"), "{full}");
    assert!(full.contains("function bindMotionGestures"), "{full}");
    assert!(full.contains("function installMotionExitHook"), "{full}");
    assert!(full.contains("installMotionExitHook();"), "{full}");
    assert!(full.contains("function mountMotionPath"), "{full}");
    assert_eq!(super::bundle::include_motion_module("missing.js"), "");
}

#[test]
fn inject_motion_styles_and_scripts_handle_document_and_fragments() {
    let with_head = "<html><head><title>x</title></head><body></body></html>";
    let styled = inject_motion_styles(with_head);
    assert!(styled.contains("prefers-reduced-motion"), "{styled}");
    assert!(styled.contains("data-insular-motion-draw"), "{styled}");
    assert!(styled.contains("data-insular-motion-follow"), "{styled}");
    assert!(styled.contains("offset-distance"), "{styled}");
    assert!(styled.contains("<noscript>"), "{styled}");
    assert!(
        styled.find("<style>").unwrap() < styled.find("</head>").unwrap(),
        "{styled}"
    );
    assert!(
        inject_motion_styles("<p>x</p>").starts_with("<style>"),
        "fragment should be prefixed"
    );

    let with_body = "<html><body><p>x</p></body></html>";
    let scripted = inject_motion_script(with_body, "/motion-abc.js");
    assert!(
        scripted
            .ends_with("<script type=\"module\" src=\"/motion-abc.js\"></script></body></html>"),
        "{scripted}"
    );
    assert_eq!(
        inject_motion_script("<p>x</p>", "/motion-abc.js"),
        "<p>x</p><script type=\"module\" src=\"/motion-abc.js\"></script>"
    );
}

#[test]
fn inject_motion_nodes_cover_head_body_and_fragments() {
    let nodes = vec![mrk::Node::Element(mrk::el("html").set_children(vec![
        mrk::Node::Element(mrk::el("head").set_children(vec![mrk::Node::Element(
            mrk::el("title").set_children(vec![mrk::Node::from("x")]),
        )])),
        mrk::Node::Element(mrk::el("body").set_children(vec![mrk::Node::from("x")])),
    ]))];
    let styled = inject_motion_styles_nodes(&nodes);
    let rendered = crate::render_nodes(&styled);
    assert!(
        rendered.contains("<head><style data-insular-motion-styles>"),
        "{rendered}"
    );
    assert!(rendered.contains("data-insular-motion-draw"), "{rendered}");
    assert!(
        rendered.contains("data-insular-motion-follow"),
        "{rendered}"
    );
    assert!(rendered.contains("<noscript><style>"), "{rendered}");

    let fragment = vec![mrk::Node::Element(
        mrk::el("p").set_children(vec![mrk::Node::from("x")]),
    )];
    let styled_fragment = inject_motion_styles_nodes(&fragment);
    assert!(crate::render_nodes(&styled_fragment).starts_with("<style"));

    let empty = inject_motion_script_nodes(&nodes, &MotionUsage::default(), "/m.js");
    assert_eq!(crate::render_nodes(&empty), crate::render_nodes(&nodes));

    let usage = usage(&[MotionFeature::Tween]);
    let scripted = inject_motion_script_nodes(&nodes, &usage, "/m.js");
    let rendered = crate::render_nodes(&scripted);
    assert!(
        rendered.contains(r#"<body><p>x</p><script type="module" src="/m.js"></script>"#)
            || rendered.contains(r#"x<script type="module" src="/m.js"></script></body>"#),
        "{rendered}"
    );

    let scripted_fragment = inject_motion_script_nodes(&fragment, &usage, "/m.js");
    assert!(
        crate::render_nodes(&scripted_fragment)
            .ends_with(r#"<script type="module" src="/m.js"></script>"#)
    );
}

#[test]
fn collect_usage_from_html_alias_matches_collect_usage() {
    let html = r#"<div data-insular-motion='{"animate":{}}'></div>"#;
    assert_eq!(collect_usage_from_html(html), collect_usage(html));
}

fn style_node(tag: &'static str, config: &'static str, style: Option<&'static str>) -> mrk::Node {
    let mut attrs = vec![mrk::attr("data-insular-motion").value(config)];
    if let Some(style) = style {
        attrs.push(mrk::attr("data-insular-motion-style").value(style));
    }
    mrk::Node::Element(mrk::el(tag).append_attrs(attrs))
}

#[test]
fn collect_styles_sorts_dedupes_and_ignores_missing_declarations() {
    let nodes = vec![
        style_node("div", r#"{"initial":{"opacity":0}}"#, Some("ignored-id")),
        style_node(
            "div",
            r#"{"initial":{"opacity":0}}"#,
            Some("another-ignored-id"),
        ),
        style_node(
            "path",
            r#"{"initial":{"opacity":0},"pathDraw":{"from":0.25,"to":0.75}}"#,
            Some("ignored"),
        ),
        style_node(
            "div",
            r#"{"animate":{"opacity":1}}"#,
            Some("no-declarations"),
        ),
        style_node("div", "not-json", Some("bad-config")),
        style_node("div", r#"{"initial":{"opacity":0}}"#, None),
        mrk::Node::Element(
            mrk::el("div").append_attrs(vec![mrk::attr("data-insular-motion-style").value("x")]),
        ),
        mrk::Node::Element(mrk::el("div").append_attrs(vec![
            mrk::attr("data-insular-motion"),
            mrk::attr("data-insular-motion-style").value("x"),
        ])),
    ];
    let styles = collect_styles_from_nodes(&nodes);
    assert_eq!(styles.len(), 2);
    let css = styles.css();
    let opacity = r#"[data-insular-motion-style="9e40c58ddc60b42c"]{opacity:0}"#;
    let draw = r#"[data-insular-motion-style="a2519a46dcb71220"]{opacity:0;--insular-motion-dash-to:0.25}"#;
    assert_eq!(css, format!("{opacity}\n{draw}"));
    assert_eq!(styles.hash(), styles.hash());
    assert_eq!(
        styles_name(&styles),
        format!("motion-{}.css", styles.hash())
    );
    assert!(MOTION_CSS_ASSET_BUDGET >= css.len());

    let empty = collect_styles_from_nodes(&[mrk::Node::Text("x".into())]);
    assert!(empty.is_empty());
    assert_eq!(empty.css(), "");
    assert_eq!(collect_styles_from_html("<<bad"), MotionStyles::default());
    assert_eq!(
        collect_styles_from_html(&crate::render_nodes(&nodes)),
        styles
    );
    assert_eq!(
        collect_styles_from_nodes(&[style_node("div", r#"{"initial":{"opacity":0}}"#, Some("x"))])
            .len(),
        1
    );
}

#[test]
fn inject_motion_rule_styles_places_rules_before_author_styles() {
    let styles =
        collect_styles_from_nodes(&[style_node("div", r#"{"initial":{"opacity":0}}"#, Some("x"))]);
    let rule = r#"[data-insular-motion-style="9e40c58ddc60b42c"]{opacity:0}"#;
    let html = r#"<html><head lang="en"><link rel="stylesheet" href="/site.css"></head><body></body></html>"#;
    let injected = inject_motion_rule_styles(html, &styles);
    let block = format!("<style data-insular-motion-rules>{rule}</style>");
    assert!(
        injected.starts_with(&format!("<html><head lang=\"en\">{block}")),
        "{injected}"
    );
    assert!(
        injected.find(&block).unwrap() < injected.find("/site.css").unwrap(),
        "{injected}"
    );
    assert_eq!(
        inject_motion_rule_styles(html, &MotionStyles::default()),
        html
    );
    assert_eq!(
        inject_motion_rule_styles("<head></head><p>x</p>", &styles),
        format!("<head>{block}</head><p>x</p>")
    );
    assert_eq!(
        inject_motion_rule_styles("<p>x</p></head>", &styles),
        format!("<p>x</p>{block}</head>")
    );
    assert_eq!(
        inject_motion_rule_styles("<p>x</p>", &styles),
        format!("{block}<p>x</p>")
    );
    assert_eq!(
        inject_motion_rule_styles("<headx></headx>", &styles),
        format!("{block}<headx></headx>")
    );

    let nodes = vec![mrk::Node::Element(mrk::el("html").set_children(vec![
        mrk::Node::Element(mrk::el("head").set_children(vec![mrk::Node::Element(
            mrk::el("link").append_attrs(vec![mrk::attr("rel").value("stylesheet")]),
        )])),
        mrk::Node::Element(mrk::el("body")),
    ]))];
    let injected_nodes = inject_motion_rule_styles_nodes(&nodes, &styles);
    let rendered = crate::render_nodes(&injected_nodes);
    assert!(
        rendered.starts_with(&format!("<html><head>{block}")),
        "{rendered}"
    );
    assert_eq!(
        crate::render_nodes(&inject_motion_rule_styles_nodes(
            &nodes,
            &MotionStyles::default()
        )),
        crate::render_nodes(&nodes)
    );
    let fragment = vec![mrk::Node::Element(mrk::el("p"))];
    assert!(
        crate::render_nodes(&inject_motion_rule_styles_nodes(&fragment, &styles))
            .starts_with(&block)
    );
}

#[test]
fn motion_css_asset_budget_covers_representative_rules() {
    let nodes = vec![
        style_node("article", r#"{"initial":{"opacity":0,"y":12}}"#, Some("x")),
        style_node(
            "path",
            r#"{"initial":{"opacity":0},"pathDraw":{"from":0,"to":1}}"#,
            Some("x"),
        ),
        style_node(
            "circle",
            r#"{"pathFollow":{"path":"M0 0 L100 0","from":0,"to":1}}"#,
            Some("x"),
        ),
    ];
    let styles = collect_styles_from_nodes(&nodes);
    let css = styles.css();
    assert!(css.len() <= MOTION_CSS_ASSET_BUDGET, "{}", css.len());
    assert_eq!(MOTION_CSS_ASSET_BUDGET, 2048);
}
