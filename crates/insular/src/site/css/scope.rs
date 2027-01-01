use super::*;

/// Error returned when a stylesheet cannot be parsed for scoping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CssScopeError {
    /// The CSS parser rejected the stylesheet.
    Parse(String),
}

impl std::fmt::Display for CssScopeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for CssScopeError {}

/// Prefix every top-level selector in `source` with `.scope_class` so the
/// stylesheet only matches elements inside a component root that carries the
/// scope class.
///
/// Rules nested inside other rules are left unchanged because CSS nesting
/// already resolves them against the scoped parent selector. At-rules that
/// contain rule lists (`@media`, `@supports`, `@container`, `@layer`) are
/// recursed into; `@keyframes`, `@font-face`, `@page`, `@import`, `@charset`,
/// and `@namespace` are emitted unchanged. `@scope` blocks are also left
/// untouched.
pub fn scope_css(source: &str, scope_class: &str) -> Result<String, CssScopeError> {
    use mrk_css::Renderable;

    let sheet = mrk_css::css::parse_stylesheet_fallible(source)
        .map_err(|error| CssScopeError::Parse(error.to_string()))?;
    let mut items = sheet.items().to_vec();
    scope_items(&mut items, scope_class, false);
    Ok(mrk_css::css::StyleSheet::from_items(items).render())
}

fn scope_items(
    items: &mut [mrk_css::css::at_rules::RuleOrAtRule],
    scope_class: &str,
    inside_rule: bool,
) {
    for item in items {
        match item {
            mrk_css::css::at_rules::RuleOrAtRule::Rule(rule) => {
                scope_rule(rule, scope_class, inside_rule);
            }
            mrk_css::css::at_rules::RuleOrAtRule::AtRule(at_rule) => {
                scope_at_rule(at_rule, scope_class, inside_rule);
            }
        }
    }
}

fn scope_rule(rule: &mut mrk_css::css::rule::Rule, scope_class: &str, inside_rule: bool) {
    if !inside_rule {
        for selector in &mut rule.selectors {
            *selector = mrk_css::css::selector::Selector::Descendant(
                Box::new(mrk_css::css::selector::Selector::Class(Cow::Owned(
                    scope_class.to_string(),
                ))),
                Box::new(selector.clone()),
            );
        }
    }

    for nested in &mut rule.nested {
        match nested {
            mrk_css::css::rule::NestedBlock::Rule(rule) => scope_rule(rule, scope_class, true),
            mrk_css::css::rule::NestedBlock::AtRule(at_rule) => {
                scope_at_rule(at_rule, scope_class, true);
            }
        }
    }
}

fn scope_at_rule(
    at_rule: &mut mrk_css::css::at_rules::AtRule,
    scope_class: &str,
    inside_rule: bool,
) {
    use mrk_css::css::at_rules::AtRule;

    match at_rule {
        AtRule::Media { rules, .. }
        | AtRule::Supports { rules, .. }
        | AtRule::Container { rules, .. }
        | AtRule::Layer { rules, .. }
            if !inside_rule =>
        {
            scope_items(rules, scope_class, false);
        }
        _ => {}
    }
}
