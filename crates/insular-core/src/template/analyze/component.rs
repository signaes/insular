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

/// Compute the scope class for a component from its optional local config.
pub(super) fn compute_scope_class(html_path: &Path) -> Option<String> {
    let config = component_config::load(html_path);

    if config.css.scope == CssScope::Local {
        Some(component_config::scope_class(&html_path.to_string_lossy()))
    } else {
        None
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
    let mut prop_names_seen = BTreeSet::new();

    for attr in attributes {
        if is_forwarded_attribute(&attr.name) {
            forwarded.push(attr);
            continue;
        }

        let prop_name = attr.name.replace('-', "_");

        if !prop_names_seen.insert(prop_name.clone()) {
            analyzer.diagnostics.push(analyzer.diagnostic(
                &el.span,
                &format!("prop `{prop_name}` is set more than once"),
            ));
        }

        props.insert(prop_name, attr.value);
    }

    if def.builtin == Some(BuiltinComponent::Motion) {
        let mut reported = BTreeSet::new();

        for prop in props.keys() {
            if crate::template::motion::is_deferred_prop(prop) && reported.insert(prop.clone()) {
                analyzer.diagnostics.push(analyzer.diagnostic(
                    &el.span,
                    &format!(
                        "motion prop `{}` is not supported yet (deferred motion slice)",
                        prop
                    ),
                ));
            }
        }
    }

    let (default_slot, named_slots) = extract_slots(analyzer, &el.children)?;
    validate_slots(analyzer, &default_slot, &named_slots, &def);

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

fn is_forwarded_attribute(name: &str) -> bool {
    name == "class"
        || name == "id"
        || name == "style"
        || name.starts_with("data-")
        || name.starts_with("aria-")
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
