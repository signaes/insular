//! MDX JSX element, attribute, and child lowering.

use oxc_ast::ast::{
    JSXAttribute, JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXChild, JSXElement,
    JSXElementName, JSXExpression, JSXExpressionContainer, JSXFragment,
};
use oxc_span::GetSpan;

use crate::runtime::markdown::markdown_to_html;
use crate::site::tsx::PropSpec;

use super::context::LowerCtx;
use super::expr::{lower_expression, unwrap_expression};
use super::mapping::{escape_attribute, escape_text, is_void_tag};

struct ResolvedTag {
    name: String,
    is_void: bool,
    typed_props: Option<Vec<PropSpec>>,
}

/// Lower a JSX element to Insular template markup.
pub(crate) fn lower_element(
    element: &JSXElement<'_>,
    directive: Option<(&str, String)>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
) -> String {
    let element_offset = ctx.source_offset(element.span.start as usize, delta);
    let Some(tag) = resolve_tag(&element.opening_element.name, ctx, delta) else {
        return String::new();
    };
    let mut attributes = String::new();

    if let Some((name, value)) = directive {
        if value.is_empty() {
            attributes.push_str(&format!(" {name}"));
        } else {
            attributes.push_str(&format!(" {name}=\"{}\"", escape_attribute(&value)));
        }
    }

    let mut prop_names = Vec::new();

    for item in &element.opening_element.attributes {
        match item {
            JSXAttributeItem::Attribute(attribute) => {
                if let Some((name, rendered)) = lower_attribute(attribute, ctx, delta) {
                    prop_names.push(name);
                    attributes.push_str(&rendered);
                }
            }
            _ => {
                ctx.error_at(element_offset, "spread attributes are not supported in MDX");
            }
        }
    }

    if let Some(props) = &tag.typed_props {
        validate_typed_props(&tag.name, props, &prop_names, ctx, element_offset);
    }

    let children = lower_children(&element.children, ctx, delta);

    if tag.is_void {
        format!("<{}{attributes}>", tag.name)
    } else {
        format!("<{}{attributes}>{children}</{}>", tag.name, tag.name)
    }
}

fn resolve_tag(
    name: &JSXElementName<'_>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
) -> Option<ResolvedTag> {
    match name {
        JSXElementName::Identifier(identifier) => {
            let raw = identifier.name.as_str();
            let lower = raw.to_ascii_lowercase();
            let target = ctx.mapping.get(&lower).cloned();
            let output = target.unwrap_or_else(|| lower.clone());
            let is_void = is_void_tag(&output);
            Some(ResolvedTag {
                name: output,
                is_void,
                typed_props: None,
            })
        }
        JSXElementName::IdentifierReference(identifier) => {
            let local = identifier.name.as_str();
            let offset = ctx.source_offset(identifier.span.start as usize, delta);
            let Some(info) = ctx.imports.by_local.get(local).cloned() else {
                ctx.error_at(
                    offset,
                    format!("unknown MDX component `<{local}>` is not imported"),
                );
                return None;
            };
            let mapped = ctx
                .mapping
                .get(&local.to_ascii_lowercase())
                .or_else(|| ctx.mapping.get(&info.tag.to_ascii_lowercase()));
            let output = match mapped {
                Some(target) => target.clone(),
                None => info.tag.clone(),
            };
            let mapped_away = mapped.is_some();
            Some(ResolvedTag {
                name: output.clone(),
                is_void: is_void_tag(&output),
                typed_props: if mapped_away { None } else { info.props },
            })
        }
        other => {
            ctx.error_at(
                ctx.source_offset(other.span().start as usize, delta),
                "unsupported JSX element name in MDX",
            );
            None
        }
    }
}

fn validate_typed_props(
    tag: &str,
    decls: &[PropSpec],
    supplied: &[String],
    ctx: &mut LowerCtx<'_>,
    element_offset: usize,
) {
    for decl in decls {
        if !decl.optional && !supplied.iter().any(|name| name == &decl.name) {
            ctx.error_at(
                element_offset,
                format!(
                    "component `<{tag}>` is missing required prop `{}`",
                    decl.name
                ),
            );
        }
    }

    for name in supplied {
        if decls.iter().any(|decl| &decl.name == name) {
            continue;
        }
        if is_forwarded_prop(name) {
            continue;
        }
        ctx.error_at(
            element_offset,
            format!("component `<{tag}>` has no prop `{name}`"),
        );
    }
}

fn is_forwarded_prop(name: &str) -> bool {
    matches!(name, "class" | "id" | "style" | "island" | "slot" | "key")
        || name.starts_with("data-")
        || name.starts_with("aria-")
}

fn lower_attribute(
    attribute: &JSXAttribute<'_>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
) -> Option<(String, String)> {
    let JSXAttributeName::Identifier(identifier) = &attribute.name else {
        ctx.error_at(
            ctx.source_offset(attribute.span.start as usize, delta),
            "namespaced attributes are not supported in MDX",
        );
        return None;
    };
    let name = identifier.name.as_str();

    if name == "key" {
        return None;
    }

    match &attribute.value {
        None => Some((name.to_string(), format!(" {}", attribute_name(name)))),
        Some(JSXAttributeValue::StringLiteral(literal)) => {
            let rendered_name = attribute_name(name);
            Some((
                name.to_string(),
                format!(
                    " {rendered_name}=\"{}\"",
                    escape_attribute(literal.value.as_str())
                ),
            ))
        }
        Some(JSXAttributeValue::ExpressionContainer(container)) => {
            let rendered = lower_attribute_expression(name, &container.expression, ctx, delta);
            Some((name.to_string(), rendered))
        }
        Some(_) => {
            ctx.error_at(
                ctx.source_offset(attribute.span.start as usize, delta),
                format!("unsupported attribute value for `{name}` in MDX"),
            );
            None
        }
    }
}

fn attribute_name(name: &str) -> String {
    if name == "island" {
        ":island".to_string()
    } else {
        name.to_string()
    }
}

fn lower_attribute_expression(
    name: &str,
    expression: &JSXExpression<'_>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
) -> String {
    match expression {
        JSXExpression::EmptyExpression(_) => String::new(),
        JSXExpression::StringLiteral(literal) => format!(
            " {}=\"{}\"",
            attribute_name(name),
            escape_attribute(literal.value.as_str())
        ),
        JSXExpression::NumericLiteral(literal) => {
            format!(" {}=\"{}\"", attribute_name(name), literal.value)
        }
        JSXExpression::BooleanLiteral(literal) if literal.value => {
            format!(" {}", attribute_name(name))
        }
        JSXExpression::BooleanLiteral(_) | JSXExpression::NullLiteral(_) => String::new(),
        JSXExpression::TemplateLiteral(template) => {
            let value = lower_template_literal(template, ctx, delta, escape_attribute);
            format!(" {}=\"{value}\"", attribute_name(name))
        }
        JSXExpression::ObjectExpression(_) if name == "style" => {
            ctx.error_at(
                ctx.source_offset(expression.span().start as usize, delta),
                "`style` objects are not supported in MDX; use design tokens, classes, or motion instead",
            );
            String::new()
        }
        other => other
            .as_expression()
            .map(|inner| {
                let lowered = lower_expression(inner, ctx, delta);
                format!(" {}=\"{{{{ {lowered} }}}}\"", attribute_name(name))
            })
            .unwrap_or_default(),
    }
}

fn lower_children(children: &[JSXChild<'_>], ctx: &mut LowerCtx<'_>, delta: isize) -> String {
    let mut output = String::new();

    for child in children {
        output.push_str(&lower_child(child, ctx, delta));
    }
    output
}

fn lower_child(child: &JSXChild<'_>, ctx: &mut LowerCtx<'_>, delta: isize) -> String {
    match child {
        JSXChild::Text(text) => lower_jsx_text(text.value.as_str()),
        JSXChild::Element(element) => lower_element(element, None, ctx, delta),
        JSXChild::Fragment(fragment) => lower_fragment(fragment, ctx, delta),
        JSXChild::Spread(spread) => {
            ctx.error_at(
                ctx.source_offset(spread.span.start as usize, delta),
                "JSX spread children are not supported in MDX",
            );
            String::new()
        }
        JSXChild::ExpressionContainer(container) => lower_child_expression(container, ctx, delta),
    }
}

/// Lower an MDX JSX fragment to its lowered children.
pub(crate) fn lower_fragment(
    fragment: &JSXFragment<'_>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
) -> String {
    lower_children(&fragment.children, ctx, delta)
}

fn lower_jsx_text(text: &str) -> String {
    let trimmed = text.trim();

    if trimmed.is_empty() {
        return String::new();
    }

    let html = markdown_to_html(trimmed);

    if is_block_markdown(trimmed) {
        return html;
    }

    strip_single_paragraph(&html)
}

fn is_block_markdown(text: &str) -> bool {
    if text.contains("\n\n") {
        return true;
    }

    text.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with('#')
            || line.starts_with("- ")
            || line.starts_with("* ")
            || line.starts_with("> ")
            || line.starts_with("```")
            || line.starts_with("~~~")
            || line.starts_with("1. ")
    })
}

fn strip_single_paragraph(html: &str) -> String {
    let trimmed = html.trim_end_matches('\n');

    if let Some(inner) = trimmed
        .strip_prefix("<p>")
        .and_then(|rest| rest.strip_suffix("</p>"))
    {
        inner.to_string()
    } else {
        html.to_string()
    }
}

fn lower_child_expression(
    container: &JSXExpressionContainer<'_>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
) -> String {
    match &container.expression {
        JSXExpression::EmptyExpression(_) => String::new(),
        JSXExpression::NullLiteral(_) => String::new(),
        JSXExpression::BooleanLiteral(_) => String::new(),
        JSXExpression::StringLiteral(literal) => escape_text(literal.value.as_str()),
        JSXExpression::ConditionalExpression(conditional) => {
            lower_conditional_child(conditional, ctx, delta)
        }
        JSXExpression::LogicalExpression(logical)
            if logical.operator == oxc_ast::ast::LogicalOperator::And =>
        {
            lower_and_child(logical, ctx, delta)
        }
        JSXExpression::TemplateLiteral(template) => {
            lower_template_literal(template, ctx, delta, escape_text)
        }
        other => other
            .as_expression()
            .map(|inner| {
                let lowered = lower_expression(inner, ctx, delta);
                format!("{{{{ {lowered} }}}}")
            })
            .unwrap_or_default(),
    }
}

enum ChildKind<'a> {
    Element(&'a JSXElement<'a>),
    Null,
    Value,
}

fn child_kind<'a>(expression: &'a oxc_ast::ast::Expression<'a>) -> ChildKind<'a> {
    match unwrap_expression(expression) {
        oxc_ast::ast::Expression::JSXElement(element) => ChildKind::Element(element),
        oxc_ast::ast::Expression::NullLiteral(_) => ChildKind::Null,
        oxc_ast::ast::Expression::BooleanLiteral(literal) if !literal.value => ChildKind::Null,
        _ => ChildKind::Value,
    }
}

fn lower_conditional_child(
    conditional: &oxc_ast::ast::ConditionalExpression<'_>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
) -> String {
    let consequent = child_kind(&conditional.consequent);
    let alternate = child_kind(&conditional.alternate);

    match (consequent, alternate) {
        (ChildKind::Element(cons), ChildKind::Element(alt)) => {
            let condition = lower_expression(&conditional.test, ctx, delta);
            format!(
                "{}{}",
                lower_element(cons, Some((":if", condition)), ctx, delta),
                lower_element(alt, Some((":else", String::new())), ctx, delta)
            )
        }
        (ChildKind::Element(cons), ChildKind::Null) => {
            let condition = lower_expression(&conditional.test, ctx, delta);
            lower_element(cons, Some((":if", condition)), ctx, delta)
        }
        (ChildKind::Null, ChildKind::Element(alt)) => {
            let condition = lower_expression(&conditional.test, ctx, delta);
            lower_element(alt, Some((":if", format!("!({condition})"))), ctx, delta)
        }
        (ChildKind::Null, ChildKind::Null) => String::new(),
        (ChildKind::Element(_), ChildKind::Value) | (ChildKind::Value, ChildKind::Element(_)) => {
            ctx.error_at(
                ctx.source_offset(conditional.span.start as usize, delta),
                "conditional branches must both be JSX elements or values",
            );
            String::new()
        }
        _ => {
            let test = lower_expression(&conditional.test, ctx, delta);
            let consequent = lower_expression(&conditional.consequent, ctx, delta);
            let alternate = lower_expression(&conditional.alternate, ctx, delta);
            format!("{{{{ ({test} ? {consequent} : {alternate}) }}}}")
        }
    }
}

fn lower_and_child(
    logical: &oxc_ast::ast::LogicalExpression<'_>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
) -> String {
    let condition = lower_expression(&logical.left, ctx, delta);

    match unwrap_expression(&logical.right) {
        oxc_ast::ast::Expression::JSXElement(element) => {
            lower_element(element, Some((":if", condition)), ctx, delta)
        }
        oxc_ast::ast::Expression::NullLiteral(_) => String::new(),
        oxc_ast::ast::Expression::BooleanLiteral(literal) if !literal.value => String::new(),
        _ => {
            let right = lower_expression(&logical.right, ctx, delta);
            format!("{{{{ ({condition} && {right}) }}}}")
        }
    }
}

fn lower_template_literal(
    template: &oxc_ast::ast::TemplateLiteral<'_>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
    escape: fn(&str) -> String,
) -> String {
    let mut output = String::new();

    for (index, quasi) in template.quasis.iter().enumerate() {
        let cooked = quasi
            .value
            .cooked
            .as_deref()
            .unwrap_or(quasi.value.raw.as_str());
        output.push_str(&escape(cooked));

        if let Some(expression) = template.expressions.get(index) {
            let lowered = lower_expression(expression, ctx, delta);
            output.push_str(&format!("{{{{ {lowered} }}}}"));
        }
    }

    output
}
