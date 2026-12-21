//! Directive and attribute extraction and parsing.

use crate::error::TemplateError;
use crate::expr::{Expr, parse as parse_expr};
use crate::template::ast::{AttrChunk, Attribute, Directive, SaltBinding};

use super::analyzer::Analyzer;
use super::bridge::validate_bridge_value;
use super::salt::parse_salt_binding;
use super::text::parse_attr_value;

/// Directives, salt bindings, and regular attributes extracted from an element.
pub(super) type ExtractedAttrs = (Vec<Directive>, Vec<SaltBinding>, Vec<Attribute>);

pub(super) fn extract_directives_and_salt(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
) -> Result<ExtractedAttrs, TemplateError> {
    let mut directives = Vec::new();
    let mut salt = Vec::new();
    let mut attributes = Vec::new();

    for attr in &el.attributes {
        if let Some(stripped) = attr.name.strip_prefix(':') {
            let directive = parse_directive(analyzer, stripped, attr)?;
            directives.push(directive);
            continue;
        }

        if attr.name.starts_with('@') {
            salt.extend(parse_salt_binding(analyzer, attr));
            continue;
        }

        attributes.push(analyze_attribute(attr));
    }

    Ok((directives, salt, attributes))
}

fn parse_directive(
    analyzer: &mut Analyzer<'_, '_>,
    name: &str,
    attr: &mrk_parse_html::Attribute,
) -> Result<Directive, TemplateError> {
    let value = attr.value.as_deref().unwrap_or("");
    let value_span = attr.value.span();

    match name {
        "each" => parse_each(analyzer, value, value_span),
        "if" => parse_expr_directive(analyzer, value, value_span, Directive::If),
        "else-if" => parse_expr_directive(analyzer, value, value_span, Directive::ElseIf),
        "else" => Ok(Directive::Else),
        "html" => parse_expr_directive(analyzer, value, value_span, Directive::Html),
        "island" => Ok(Directive::Island(value.to_string())),
        "version" => Ok(Directive::Version(value.to_string())),
        "bridge" => {
            if let Err(err) = validate_bridge_value(value) {
                analyzer
                    .diagnostics
                    .push(analyzer.diagnostic(&value_span.unwrap_or_default(), &err.to_string()));
            }
            Ok(Directive::Bridge(value.to_string()))
        }
        "bridge-stream" => {
            if value.trim().is_empty() {
                analyzer.diagnostics.push(analyzer.diagnostic(
                    &value_span.unwrap_or_default(),
                    "`:bridge-stream` requires a URL value",
                ));
            }
            Ok(Directive::BridgeStream(value.to_string()))
        }
        _ => {
            let message = format!("unknown directive `:{name}`");
            analyzer
                .diagnostics
                .push(analyzer.diagnostic(&attr.name_span, &message));
            Ok(Directive::Island(String::new()))
        }
    }
}

fn parse_each(
    analyzer: &mut Analyzer<'_, '_>,
    value: &str,
    span: Option<mrk_parse_html::Span>,
) -> Result<Directive, TemplateError> {
    let parts: Vec<&str> = value.splitn(2, " in ").collect();

    if parts.len() != 2 {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &span.unwrap_or_default(),
            "`:each` requires `binding in expression`",
        ));
        return Ok(Directive::Each {
            binding: String::new(),
            index: None,
            expr: Expr::Literal(crate::Value::Null),
        });
    }

    let binding_part = parts[0].trim();
    let stripped = binding_part
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(binding_part);
    let mut bindings = stripped.split(',').map(str::trim).filter(|s| !s.is_empty());
    let binding = bindings.next().unwrap_or("").to_string();
    let index = bindings.next().map(ToString::to_string);

    let expr = parse_expr(parts[1].trim()).map_err(|err| {
        TemplateError::new(analyzer.diagnostic(&span.unwrap_or_default(), &err.to_string()))
    })?;

    Ok(Directive::Each {
        binding,
        index,
        expr,
    })
}

fn parse_expr_directive<F>(
    analyzer: &mut Analyzer<'_, '_>,
    value: &str,
    span: Option<mrk_parse_html::Span>,
    ctor: F,
) -> Result<Directive, TemplateError>
where
    F: FnOnce(Expr) -> Directive,
{
    let expr = parse_expr(value).map_err(|err| {
        TemplateError::new(analyzer.diagnostic(&span.unwrap_or_default(), &err.to_string()))
    })?;

    Ok(ctor(expr))
}

fn analyze_attribute(attr: &mrk_parse_html::Attribute) -> Attribute {
    let value = match attr.value.as_deref() {
        Some(value) => parse_attr_value(value),
        None => vec![AttrChunk::Static(String::new())],
    };

    Attribute {
        name: attr.name.clone(),
        value,
    }
}
