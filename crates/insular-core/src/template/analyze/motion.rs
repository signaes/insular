//! Built-in motion component attribute and path-preset validation.

use std::collections::{BTreeMap, BTreeSet};

use crate::Value;
use crate::expr::Expr;
use crate::template::ast::{AttrChunk, Attribute};
use crate::template::motion::{
    canonical_prop_name, is_deferred_prop, is_svg_motion_attr, is_svg_motion_shape_tag,
    is_svg_motion_tag, is_valid_motion_tag, is_valid_svg_path_data,
};

use super::analyzer::Analyzer;
use super::component::attribute_name_span;

/// Resolve a static `as` target from raw motion attributes.
pub(super) fn static_target(attributes: &[Attribute]) -> Option<String> {
    let attribute = attributes.iter().find(|attribute| attribute.name == "as")?;
    let raw = single_static_text(&attribute.value)?;
    let tag = raw.trim().to_ascii_lowercase();

    if is_valid_motion_tag(&tag) {
        Some(tag)
    } else {
        Some("div".to_string())
    }
}

/// Whether the motion invocation statically targets an SVG element.
pub(super) fn is_svg_target(attributes: &[Attribute]) -> bool {
    static_target(attributes).is_some_and(|tag| is_svg_motion_tag(&tag))
}

/// Whether the motion invocation statically targets an SVG drawable shape.
fn is_shape_target(attributes: &[Attribute]) -> bool {
    static_target(attributes).is_some_and(|tag| is_svg_motion_shape_tag(&tag))
}

/// Whether `name` is an SVG attribute forwarded onto this motion target.
pub(super) fn is_forwarded_svg_attr(attributes: &[Attribute], name: &str) -> bool {
    is_svg_target(attributes) && is_svg_motion_attr(name)
}

fn single_static_text(chunks: &[AttrChunk]) -> Option<String> {
    match chunks {
        [AttrChunk::Static(text)] => Some(text.clone()),
        _ => None,
    }
}

/// Report an SVG attribute used without a static SVG `as` target.
pub(super) fn report_svg_attr_without_svg_target(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    name: &str,
) {
    analyzer.diagnostics.push(analyzer.diagnostic(
        &attribute_name_span(el, name),
        &format!(
            "SVG attribute `{name}` on a motion component requires an SVG `as` target (for example `as=\"path\"` or `as=\"svg\"`)"
        ),
    ));
}

/// Validate deferred motion props and path preset props.
pub(super) fn validate_motion_props(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    props: &BTreeMap<String, Vec<AttrChunk>>,
    prop_attrs: &[(String, String)],
    attributes: &[Attribute],
) {
    let mut reported = BTreeSet::new();

    for prop in props.keys() {
        if is_deferred_prop(prop) && reported.insert(prop.clone()) {
            analyzer.diagnostics.push(analyzer.diagnostic(
                &el.span,
                &format!(
                    "motion prop `{}` is not supported yet (deferred motion slice)",
                    prop
                ),
            ));
        }
    }

    if let Some((prop_name, chunks)) = find_prop(props, "pathDraw") {
        validate_path_draw(analyzer, el, prop_attrs, prop_name, chunks, attributes);
    }

    if let Some((prop_name, chunks)) = find_prop(props, "pathFollow") {
        validate_path_follow(analyzer, el, prop_attrs, prop_name, chunks);
    }
}

fn find_prop<'a>(
    props: &'a BTreeMap<String, Vec<AttrChunk>>,
    canonical: &str,
) -> Option<(&'a String, &'a Vec<AttrChunk>)> {
    props
        .iter()
        .find(|(name, _)| canonical_prop_name(name) == Some(canonical))
}

fn prop_span(
    el: &mrk_parse_html::Element,
    prop_attrs: &[(String, String)],
    prop_name: &str,
) -> mrk_parse_html::Span {
    let raw = prop_attrs
        .iter()
        .find(|(name, _)| name == prop_name)
        .map(|(_, raw)| raw.as_str())
        .unwrap_or(prop_name);

    attribute_name_span(el, raw)
}

fn validate_path_draw(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    prop_attrs: &[(String, String)],
    prop_name: &str,
    chunks: &[AttrChunk],
    attributes: &[Attribute],
) {
    let span = prop_span(el, prop_attrs, prop_name);

    if !is_shape_target(attributes) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &span,
            "motion prop `pathDraw` requires a static SVG shape `as` target (`path`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, or `rect`)",
        ));
    }

    if let Some(entries) = static_object(chunks) {
        validate_path_range(analyzer, span, entries, "pathDraw");
    }
}

fn validate_path_follow(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    prop_attrs: &[(String, String)],
    prop_name: &str,
    chunks: &[AttrChunk],
) {
    let span = prop_span(el, prop_attrs, prop_name);
    let Some(entries) = static_object(chunks) else {
        return;
    };

    validate_path_string(analyzer, span, entries);
    validate_path_range(analyzer, span, entries, "pathFollow");
}

fn validate_path_string(
    analyzer: &mut Analyzer<'_, '_>,
    span: mrk_parse_html::Span,
    entries: &BTreeMap<String, Expr>,
) {
    let Some(value) = entries.get("path") else {
        analyzer
            .diagnostics
            .push(analyzer.diagnostic(&span, "motion prop `pathFollow` requires a `path` string"));
        return;
    };

    match value {
        Expr::Literal(Value::Str(path)) if is_valid_svg_path_data(path) => {}
        Expr::Literal(Value::Str(_)) => analyzer.diagnostics.push(analyzer.diagnostic(
            &span,
            "motion prop `pathFollow` requires valid SVG path data starting with `M` or `m`",
        )),
        Expr::Literal(_) => analyzer
            .diagnostics
            .push(analyzer.diagnostic(&span, "motion prop `pathFollow` `path` must be a string")),
        _ => {}
    }
}

fn validate_path_range(
    analyzer: &mut Analyzer<'_, '_>,
    span: mrk_parse_html::Span,
    entries: &BTreeMap<String, Expr>,
    prop: &str,
) {
    for key in ["from", "to"] {
        let Some(expr) = entries.get(key) else {
            continue;
        };

        if !range_value_is_valid(expr) {
            analyzer.diagnostics.push(analyzer.diagnostic(
                &span,
                &format!("motion prop `{prop}` `{key}` must be a number between 0 and 1"),
            ));
        }
    }
}

fn range_value_is_valid(expr: &Expr) -> bool {
    match expr {
        Expr::Literal(Value::Int(number)) => (0..=1).contains(number),
        Expr::Literal(Value::Float(number)) => number.is_finite() && (0.0..=1.0).contains(number),
        Expr::Literal(_) => false,
        _ => true,
    }
}

fn static_object(chunks: &[AttrChunk]) -> Option<&BTreeMap<String, Expr>> {
    match chunks {
        [AttrChunk::Expr(Expr::Object(entries))] => Some(entries),
        _ => None,
    }
}
