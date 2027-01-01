//! MDX expression lowering into the Insular template expression subset.

use std::collections::BTreeMap;

use insular_core::Value;
use oxc_ast::ast::{
    BinaryOperator, Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind, PropertyKey,
    UnaryOperator,
};
use oxc_span::GetSpan;

use super::context::LowerCtx;
use super::mapping::single_quoted;
use crate::site::text::{literal_text, template_value_text};

/// Lower a JS/TS expression AST node to Insular expression source.
pub(crate) fn lower_expression(
    expression: &Expression<'_>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
) -> String {
    match unwrap_expression(expression) {
        Expression::StringLiteral(literal) => single_quoted(&literal_text(literal)),
        Expression::NumericLiteral(literal) => literal.value.to_string(),
        Expression::BooleanLiteral(literal) => literal.value.to_string(),
        Expression::NullLiteral(_) => "null".to_string(),
        Expression::Identifier(identifier) => lower_identifier(identifier.name.as_str(), ctx),
        Expression::StaticMemberExpression(member) => {
            let property = member.property.name.as_str();
            if is_props_identifier(&member.object) {
                return lower_defaulted(property, ctx);
            }
            let object = lower_expression(&member.object, ctx, delta);
            format!("{object}.{property}")
        }
        Expression::BinaryExpression(binary) => {
            let left = lower_expression(&binary.left, ctx, delta);
            let right = lower_expression(&binary.right, ctx, delta);
            let Some(operator) = binary_operator(binary.operator) else {
                ctx.error_at(
                    ctx.source_offset(binary.span.start as usize, delta),
                    "unsupported binary operator in MDX expression",
                );
                return "null".to_string();
            };
            format!("({left} {operator} {right})")
        }
        Expression::LogicalExpression(logical) => {
            let left = lower_expression(&logical.left, ctx, delta);
            let right = lower_expression(&logical.right, ctx, delta);
            let operator = match logical.operator {
                LogicalOperator::And => "&&",
                LogicalOperator::Or => "||",
                LogicalOperator::Coalesce => "??",
            };
            format!("({left} {operator} {right})")
        }
        Expression::UnaryExpression(unary) => {
            let argument = lower_expression(&unary.argument, ctx, delta);
            match unary.operator {
                UnaryOperator::LogicalNot => format!("!({argument})"),
                UnaryOperator::UnaryNegation => format!("-({argument})"),
                _ => {
                    ctx.error_at(
                        ctx.source_offset(unary.span.start as usize, delta),
                        "unsupported unary operator in MDX expression",
                    );
                    "null".to_string()
                }
            }
        }
        Expression::ConditionalExpression(conditional) => {
            let test = lower_expression(&conditional.test, ctx, delta);
            let consequent = lower_expression(&conditional.consequent, ctx, delta);
            let alternate = lower_expression(&conditional.alternate, ctx, delta);
            format!("({test} ? {consequent} : {alternate})")
        }
        Expression::ArrayExpression(array) => {
            let mut items = Vec::new();

            for element in &array.elements {
                match element.as_expression() {
                    Some(item) => items.push(lower_expression(item, ctx, delta)),
                    None => {
                        ctx.error_at(
                            ctx.source_offset(array.span.start as usize, delta),
                            "spread elements and holes are not supported in MDX expressions",
                        );
                        return "null".to_string();
                    }
                }
            }
            format!("[{}]", items.join(", "))
        }
        Expression::ObjectExpression(object) => lower_object(object, ctx, delta),
        Expression::TemplateLiteral(template) => lower_template_literal(template, ctx, delta),
        other => {
            ctx.error_at(
                ctx.source_offset(other.span().start as usize, delta),
                "unsupported MDX expression",
            );
            "null".to_string()
        }
    }
}

fn lower_template_literal(
    template: &oxc_ast::ast::TemplateLiteral<'_>,
    ctx: &mut LowerCtx<'_>,
    delta: isize,
) -> String {
    if !template.expressions.is_empty() {
        ctx.error_at(
            ctx.source_offset(template.span.start as usize, delta),
            "template literals with expressions are not supported in MDX expressions",
        );
        return "null".to_string();
    }
    let quasi = template
        .quasis
        .first()
        .map(|quasi| template_value_text(&quasi.value))
        .unwrap_or_default();
    single_quoted(&quasi)
}

fn lower_identifier(name: &str, ctx: &mut LowerCtx<'_>) -> String {
    lower_defaulted(name, ctx)
}

fn lower_defaulted(name: &str, ctx: &LowerCtx<'_>) -> String {
    match ctx.defaults.get(name) {
        Some(default) => format!("({name} ?? {})", value_literal(default)),
        None => name.to_string(),
    }
}

fn is_props_identifier(expression: &Expression<'_>) -> bool {
    matches!(unwrap_expression(expression), Expression::Identifier(identifier) if identifier.name == "props")
}

fn lower_object(object: &ObjectExpression<'_>, ctx: &mut LowerCtx<'_>, delta: isize) -> String {
    let mut entries = BTreeMap::new();

    for property in &object.properties {
        let property = match property {
            ObjectPropertyKind::ObjectProperty(property) => property,
            ObjectPropertyKind::SpreadProperty(_) => {
                ctx.error_at(
                    ctx.source_offset(object.span.start as usize, delta),
                    "object spread properties are not supported in MDX expressions",
                );
                return "null".to_string();
            }
            ObjectPropertyKind::MethodProperty(_) => {
                ctx.error_at(
                    ctx.source_offset(object.span.start as usize, delta),
                    "object methods and computed keys are not supported in MDX expressions",
                );
                return "null".to_string();
            }
        };
        if property.key.is_computed() {
            ctx.error_at(
                ctx.source_offset(property.span.start as usize, delta),
                "object methods and computed keys are not supported in MDX expressions",
            );
            return "null".to_string();
        }
        let Some(key) = object_key(&property.key) else {
            ctx.error_at(
                ctx.source_offset(property.key.span().start as usize, delta),
                "object keys must be identifiers, strings, or numbers",
            );
            return "null".to_string();
        };
        let value = lower_expression(&property.value, ctx, delta);
        entries.insert(key, value);
    }

    let rendered = entries
        .iter()
        .map(|(key, value)| format!("{}: {value}", single_quoted(key)))
        .collect::<Vec<_>>()
        .join(", ");
    format!("{{ {rendered} }}")
}

fn object_key(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(literal_text(literal)),
        PropertyKey::StaticNumericLiteral(literal) => Some(literal.value.to_string()),
        _ => None,
    }
}

fn binary_operator(operator: BinaryOperator) -> Option<&'static str> {
    match operator {
        BinaryOperator::Equality | BinaryOperator::StrictEquality => Some("=="),
        BinaryOperator::Inequality | BinaryOperator::StrictInequality => Some("!="),
        BinaryOperator::LessThan => Some("<"),
        BinaryOperator::LessEqualThan => Some("<="),
        BinaryOperator::GreaterThan => Some(">"),
        BinaryOperator::GreaterEqualThan => Some(">="),
        _ => None,
    }
}

/// Convert a frontmatter literal to Insular template expression source.
pub(crate) fn value_literal(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Int(number) => number.to_string(),
        Value::Float(number) => number.to_string(),
        Value::Str(text) => single_quoted(text.as_ref()),
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(value_literal).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Map(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(key, value)| format!("{}: {}", single_quoted(key), value_literal(value)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
    }
}

pub(crate) fn unwrap_expression<'a>(mut expression: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        match expression {
            Expression::TSSatisfiesExpression(inner) => expression = &inner.expression,
            Expression::TSAsExpression(inner) => expression = &inner.expression,
            Expression::ParenthesizedExpression(inner) => expression = &inner.expression,
            _ => return expression,
        }
    }
}
