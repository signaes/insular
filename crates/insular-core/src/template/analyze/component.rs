//! Analysis of component invocations.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;

use crate::error::TemplateError;
use crate::template::ast::{BuiltinComponent, ComponentCall, ComponentDef, Directive, Node};
use crate::template::component_config::{self, CssScope};

use super::analyzer::Analyzer;
use super::directive::extract_directives_and_salt;
use super::slot::{extract_slots, validate_slots};
use super::versioned::resolve_versioned_component;
use crate::template::motion::is_forwarded_attr;

/// Compute the scope class for a component from its optional local config.
///
/// Invalid config files emit located diagnostics instead of silently falling
/// back to the global scope.
pub(super) fn compute_scope_class(
    analyzer: &mut Analyzer<'_, '_>,
    html_path: &Path,
) -> Option<String> {
    match component_config::load(html_path) {
        Ok(config) if config.css.scope == CssScope::Local => {
            Some(component_config::scope_class(&html_path.to_string_lossy()))
        }
        Ok(_) => None,
        Err(error) => {
            analyzer.diagnostics.extend(error.diagnostics());
            None
        }
    }
}

pub(super) fn analyze_component_call(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    def: &Rc<ComponentDef>,
) -> Result<Option<Node>, TemplateError> {
    let (directives, salt, attributes) = extract_directives_and_salt(analyzer, el)?;

    if !salt.is_empty() {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &el.span,
            "salt bindings on component invocations are not supported",
        ));
    }

    if directives.iter().any(|d| matches!(d, Directive::Bridge(_))) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &el.span,
            "`:bridge` is only allowed on `<a>` and `<form>` elements",
        ));
    }

    if directives
        .iter()
        .any(|d| matches!(d, Directive::BridgeStream(_)))
    {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &el.span,
            "`:bridge-stream` is only allowed on literal HTML elements",
        ));
    }

    let mut island = None;
    let mut version = None;
    let mut other_directives = Vec::new();

    for directive in directives {
        match directive {
            Directive::Island(name) => island = Some(name),
            Directive::Version(v) => version = Some(v),
            _ => other_directives.push(directive),
        }
    }

    let def = match version {
        Some(v) => resolve_versioned_component(analyzer, def, &v),
        None => Rc::clone(def),
    };

    if def.builtin == Some(BuiltinComponent::Motion) && island.is_some() {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &el.span,
            "`:island` is not supported on built-in motion components",
        ));
    }

    if let Some(island_name) = &island
        && def.builtin.is_none()
        && !component_has_element_root(&def)
    {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &el.span,
            &format!(
                "island `{island_name}` component `{}` has no element root; island templates must render at least one element",
                def.tag
            ),
        ));
    }

    let mut props = BTreeMap::new();
    let mut forwarded = Vec::new();
    let mut prop_attrs: Vec<(String, String)> = Vec::new();
    let mut prop_names_seen = BTreeSet::new();
    let is_motion = def.builtin == Some(BuiltinComponent::Motion);

    for attr in &attributes {
        let is_svg_motion_attr =
            is_motion && super::motion::is_forwarded_svg_attr(&attributes, &attr.name);

        if is_forwarded_attribute(&attr.name) || is_svg_motion_attr {
            forwarded.push(attr.clone());
            continue;
        }

        if is_motion && crate::template::motion::is_svg_motion_attr(&attr.name) {
            super::motion::report_svg_attr_without_svg_target(analyzer, el, &attr.name);
            continue;
        }

        let prop_name = attr.name.replace('-', "_");

        if is_motion && !is_motion_prop(&prop_name) {
            let span = attribute_name_span(el, &attr.name);
            analyzer.diagnostics.push(analyzer.diagnostic(
                &span,
                &format!(
                    "motion component does not support attribute `{}`; forwarded attributes are limited to `class`, `id`, `style`, `data-*`, and `aria-*`",
                    attr.name
                ),
            ));
        }

        if !prop_names_seen.insert(prop_name.clone()) {
            analyzer.diagnostics.push(analyzer.diagnostic(
                &el.span,
                &format!("prop `{prop_name}` is set more than once"),
            ));
        }

        prop_attrs.push((prop_name.clone(), attr.name.clone()));
        props.insert(prop_name, attr.value.clone());
    }

    let schema = analyzer.aliases.prop_schema(&def.path).cloned();
    if let Some(schema) = &schema {
        check_prop_schema(analyzer, el, &def.tag, schema, &props, &prop_attrs);
    }

    if is_motion {
        super::motion::validate_motion_props(analyzer, el, &props, &prop_attrs, &attributes);
    }

    let (default_slot, named_slots) = extract_slots(analyzer, &el.children)?;
    validate_slots(analyzer, &el.span, &default_slot, &named_slots, &def);

    Ok(Some(Node::Component(ComponentCall {
        def: Rc::clone(&def),
        props,
        forwarded,
        directives: other_directives,
        salt: Vec::new(),
        island,
        default_slot,
        named_slots,
    })))
}

fn check_prop_schema(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    tag: &str,
    schema: &crate::template::prop_schema::ComponentProps,
    props: &BTreeMap<String, Vec<crate::template::ast::AttrChunk>>,
    prop_attrs: &[(String, String)],
) {
    for (prop_name, raw_name) in prop_attrs {
        match schema.prop(prop_name) {
            None => analyzer.diagnostics.push(analyzer.diagnostic(
                &attribute_name_span(el, raw_name),
                &format!("unknown prop `{prop_name}` on component `<{tag}>`"),
            )),
            Some(prop) => {
                let message = props
                    .get(prop_name)
                    .and_then(|chunks| prop.check_template_value(chunks));
                if let Some(message) = message {
                    analyzer
                        .diagnostics
                        .push(analyzer.diagnostic(&attribute_name_span(el, raw_name), &message));
                }
            }
        }
    }

    for prop in schema.props() {
        if prop.optional || props.contains_key(&prop.name) {
            continue;
        }
        analyzer.diagnostics.push(analyzer.diagnostic(
            &el.span,
            &format!(
                "missing required prop `{}` on component `<{tag}>`",
                prop.name
            ),
        ));
    }
}

fn is_forwarded_attribute(name: &str) -> bool {
    is_forwarded_attr(name)
}

fn is_motion_prop(prop_name: &str) -> bool {
    prop_name == "as" || crate::template::motion::canonical_prop_name(prop_name).is_some()
}

pub(super) fn attribute_name_span(
    el: &mrk_parse_html::Element,
    name: &str,
) -> mrk_parse_html::Span {
    el.attributes
        .iter()
        .find(|attribute| attribute.name == name)
        .map(|attribute| attribute.name_span)
        .unwrap_or(el.span)
}

fn component_has_element_root(def: &ComponentDef) -> bool {
    template_has_element_root(&def.template.roots)
}

fn template_has_element_root(roots: &[Node]) -> bool {
    roots.iter().any(|node| match node {
        Node::Element(el) => el.name != "slot",
        Node::Component(call) => component_has_element_root(&call.def),
        _ => false,
    })
}
