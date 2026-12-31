//! Tests for built-in motion analysis.

use super::*;

fn analyze_motion(source: &str) -> Result<Template, crate::TemplateError> {
    analyze(source, Path::new("page.html"))
}

#[test]
fn builtin_motion_import_registers_the_motion_component() {
    let template = analyze_motion(
        r#"<link rel="insular-import" href="insular:motion"><motion as="div" while-hover="{{ { scale: 1.1 } }}">Hi</motion>"#,
    )
    .expect("motion import should analyze");
    let root = template.roots.first().expect("root node");
    let Node::Component(call) = root else {
        panic!("expected motion component call");
    };
    assert_eq!(call.def.tag, "motion");
    assert_eq!(
        call.def.builtin,
        Some(crate::template::ast::BuiltinComponent::Motion)
    );
    assert!(call.props.contains_key("while_hover"));
    assert_eq!(call.default_slot.len(), 1);
}

#[test]
fn builtin_motion_import_supports_an_alias_tag_name() {
    let template = analyze_motion(
        r#"<link rel="insular-import" href="insular:motion" as="fade"><fade initial="{{ { opacity: 0 } }}"></fade>"#,
    )
    .expect("aliased motion import should analyze");
    let Node::Component(call) = template.roots.first().expect("root") else {
        panic!("expected component");
    };
    assert_eq!(call.def.tag, "fade");
    assert_eq!(
        call.def.builtin,
        Some(crate::template::ast::BuiltinComponent::Motion)
    );
}

#[test]
fn builtin_motion_import_rejects_named_slots_and_islands() {
    let named = analyze_motion(
        r#"<link rel="insular-import" href="insular:motion"><motion><template slot="head">x</template></motion>"#,
    )
    .expect_err("named slots are not supported");
    assert!(
        named
            .diagnostics
            .iter()
            .any(|d| d.message.contains("has no `<slot name=\"head\">`")),
        "{named:?}"
    );

    let islanded = analyze_motion(
        r#"<link rel="insular-import" href="insular:motion"><motion :island="x">Hi</motion>"#,
    )
    .expect_err("island motion should be rejected");
    assert!(
        islanded
            .diagnostics
            .iter()
            .any(|d| d.message.contains("`:island` is not supported")),
        "{islanded:?}"
    );
}

#[test]
fn builtin_motion_import_reports_unknown_namespaces_and_duplicates() {
    let unknown = analyze_motion(r#"<link rel="insular-import" href="insular:unknown">"#)
        .expect_err("unknown builtin should fail");
    assert!(
        unknown.diagnostics.iter().any(|d| d
            .message
            .contains("unknown built-in import `insular:unknown`")),
        "{unknown:?}"
    );

    let duplicate = analyze_motion(
        r#"<link rel="insular-import" href="insular:motion"><link rel="insular-import" href="insular:motion">"#,
    )
    .expect_err("duplicate motion import should fail");
    assert!(
        duplicate
            .diagnostics
            .iter()
            .any(|d| d.message.contains("duplicate import for tag `motion`")),
        "{duplicate:?}"
    );

    let duplicate_alias = analyze_motion(
        r#"<link rel="insular-import" href="insular:motion" as="m"><link rel="insular-import" href="insular:motion" as="m">"#,
    )
    .expect_err("duplicate aliased motion import should fail");
    assert!(
        duplicate_alias
            .diagnostics
            .iter()
            .any(|d| d.message.contains("duplicate import for tag `m`")),
        "{duplicate_alias:?}"
    );
}

#[test]
fn deferred_motion_slices_report_located_diagnostics() {
    for prop in ["drag", "while-drag", "layout", "scroll"] {
        let source =
            format!(r#"<link rel="insular-import" href="insular:motion"><motion {prop}></motion>"#);
        let error = analyze_motion(&source).expect_err("deferred prop should be rejected");
        assert!(
            error
                .diagnostics
                .iter()
                .any(|d| d.message.contains("deferred motion slice")),
            "{prop}: {error:?}"
        );
    }

    let template = analyze_motion(
        r#"<link rel="insular-import" href="insular:motion"><motion while-hover="{{ { scale: 1.1 } }}" while-tap="{{ { scale: 0.9 } }}" exit="{{ { opacity: 0 } }}" transition="{{ { type: 'spring' } }}"></motion>"#,
    )
    .expect("supported motion props should analyze");
    assert_eq!(template.roots.len(), 1);
}
