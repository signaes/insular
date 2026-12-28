//! Salt binding and action parsing and validation.

use crate::template::ast::{SaltAction, SaltBinding};

use super::analyzer::Analyzer;

pub(super) fn parse_salt_binding(
    analyzer: &mut Analyzer<'_, '_>,
    attr: &mrk_parse_html::Attribute,
) -> Option<SaltBinding> {
    let binding = match crate::template::salt::parser::parse_binding(&attr.name) {
        Ok(binding) => binding,
        Err(err) => {
            analyzer
                .diagnostics
                .push(analyzer.diagnostic(&attr.name_span, &err.to_string()));
            return None;
        }
    };

    const ALLOWED_MODIFIERS: &[&str] = &[
        "prevent-default",
        "stop-propagation",
        "stop-immediate-propagation",
    ];

    for modifier in &binding.modifiers {
        if !ALLOWED_MODIFIERS.contains(&modifier.as_str()) {
            analyzer.diagnostics.push(analyzer.diagnostic(
                &attr.name_span,
                &format!("unknown salt modifier `.{modifier}`"),
            ));
        }
    }

    if has_filters_on_non_key_event(&binding) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &attr.name_span,
            "salt filters are only allowed on keyboard events",
        ));
    }

    for filter in &binding.filters {
        if !is_valid_salt_filter(filter) {
            analyzer.diagnostics.push(analyzer.diagnostic(
                &attr.name_span,
                &format!("unknown salt filter `[{filter}]`"),
            ));
        }
    }

    let action = match attr.value.as_deref() {
        None | Some("") => None,
        Some(value) => parse_salt_action(analyzer, value, attr.value.span()),
    };

    if is_empty_binding(&binding, action.as_ref()) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &attr.name_span,
            "salt binding must have at least one modifier or one action",
        ));
    }

    Some(SaltBinding {
        event: binding.event,
        modifiers: binding.modifiers,
        filters: binding.filters,
        action,
    })
}

fn parse_salt_action(
    analyzer: &mut Analyzer<'_, '_>,
    value: &str,
    span: Option<mrk_parse_html::Span>,
) -> Option<SaltAction> {
    let value = value.trim();

    if value.is_empty() {
        return None;
    }

    if contains_interpolation_markers(value) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &span.unwrap_or_default(),
            "salt action values must be static",
        ));
        return None;
    }

    let action = match crate::template::salt::parser::parse_action(value) {
        Ok(action) => action,
        Err(err) => {
            analyzer
                .diagnostics
                .push(analyzer.diagnostic(&span.unwrap_or_default(), &err.to_string()));
            return None;
        }
    };

    const ALLOWED_ACTIONS: &[(&str, usize)] = &[
        ("toggle", 2),
        ("toggle-exclusive", 3),
        ("show", 1),
        ("hide", 1),
        ("add-class", 2),
        ("remove-class", 2),
        ("set-attr", 3),
        ("set-url", 2),
        ("send", 2),
        ("get", 1),
        ("post", 1),
        ("request", 1),
        ("get-component", 1),
        ("post-component", 1),
        ("put-component", 1),
    ];

    let Some((_, min_args)) = ALLOWED_ACTIONS.iter().find(|(n, _)| *n == action.name) else {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &span.unwrap_or_default(),
            &format!("unknown salt action `{}`", action.name),
        ));
        return None;
    };

    if action.args.len() < *min_args {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &span.unwrap_or_default(),
            &format!(
                "salt action `{}` requires at least {min_args} argument(s)",
                action.name
            ),
        ));
        return None;
    }

    Some(action)
}

fn is_key_event(event: &str) -> bool {
    event == "keydown" || event == "keyup" || event == "keypress"
}

fn is_valid_salt_filter(filter: &str) -> bool {
    const MODIFIERS: &[&str] = &["ctrl", "alt", "shift", "meta"];

    if MODIFIERS.contains(&filter) {
        return true;
    }

    const NAMED_KEYS: &[&str] = &[
        "esc",
        "enter",
        "space",
        "tab",
        "up",
        "down",
        "left",
        "right",
        "backspace",
        "del",
    ];

    if NAMED_KEYS.contains(&filter) {
        return true;
    }

    is_single_ascii_alphanumeric(filter)
}

fn has_filters_on_non_key_event(binding: &SaltBinding) -> bool {
    !binding.filters.is_empty() && !is_key_event(&binding.event)
}

fn is_empty_binding(binding: &SaltBinding, action: Option<&SaltAction>) -> bool {
    binding.modifiers.is_empty() && action.is_none()
}

fn contains_interpolation_markers(value: &str) -> bool {
    value.contains("{{") || value.contains("}}")
}

fn is_single_ascii_alphanumeric(filter: &str) -> bool {
    filter.len() == 1
        && filter
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
}
