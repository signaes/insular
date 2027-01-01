//! Parsing and validating component `types.ts` prop sidecars with oxc.

use std::path::Path;

use insular_core::Diagnostic;
use insular_core::template::prop_schema::{ComponentProp, ComponentPropKind, ComponentProps};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Declaration, ExportDeclaration, ExportFromDeclaration, ExportNamedDeclaration, PropertyKey,
    Statement, TSInterfaceBody, TSInterfaceDeclaration, TSLiteral, TSPropertySignature,
    TSSignature, TSType, TSTypeAliasDeclaration, TSTypeLiteral,
};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};

use crate::site::text::literal_text;

/// Parse and validate one sidecar source.
pub fn parse_source(source: &str, path: &Path) -> Result<ComponentProps, Vec<Diagnostic>> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();

    if !parsed.diagnostics.is_empty() {
        let message = parsed
            .diagnostics
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ");
        return Err(vec![Diagnostic::new(
            path,
            1,
            1,
            format!("types sidecar parse error: {message}"),
        )]);
    }

    let mut diagnostics = Vec::new();
    let mut props_declaration = None;

    for statement in &parsed.program.body {
        visit_statement(
            statement,
            source,
            path,
            &mut diagnostics,
            &mut props_declaration,
        );
    }

    let props = match props_declaration {
        Some(declaration) => extract_declared_props(declaration, source, path, &mut diagnostics),
        None => {
            push(
                &mut diagnostics,
                source,
                path,
                0,
                "types sidecar must export a type-only `Props` (for example `export type Props = { … }`)",
            );
            None
        }
    };

    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    Ok(props.unwrap_or_default())
}

enum PropsDeclaration<'a> {
    Alias(&'a TSTypeAliasDeclaration<'a>),
    Interface(&'a TSInterfaceDeclaration<'a>),
}

fn visit_statement<'a>(
    statement: &'a Statement<'a>,
    source: &str,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
    props_declaration: &mut Option<PropsDeclaration<'a>>,
) {
    match statement {
        Statement::TSTypeAliasDeclaration(_) | Statement::TSInterfaceDeclaration(_) => {}
        Statement::ImportDeclaration(import) => {
            if !import.import_kind.is_type() {
                push(
                    diagnostics,
                    source,
                    path,
                    import.span.start as usize,
                    "types sidecar must be type-only: value imports are not allowed",
                );
            }
        }
        Statement::ExportDeclaration(export) => {
            visit_export_declaration(export, source, path, diagnostics, props_declaration);
        }
        Statement::ExportNamedDeclaration(export) => {
            visit_named_export(export, source, path, diagnostics);
        }
        Statement::ExportFromDeclaration(export) => {
            visit_export_from_declaration(export, source, path, diagnostics);
        }
        Statement::ExportAllDeclaration(export) => {
            if !export.export_kind.is_type() {
                push(
                    diagnostics,
                    source,
                    path,
                    export.span.start as usize,
                    "types sidecar must be type-only: value exports are not allowed",
                );
            }
        }
        other => push(
            diagnostics,
            source,
            path,
            other.span().start as usize,
            "types sidecar must be type-only: only type declarations, type-only imports and type-only exports are allowed",
        ),
    }
}

fn visit_export_declaration<'a>(
    export: &'a ExportDeclaration<'a>,
    source: &str,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
    props_declaration: &mut Option<PropsDeclaration<'a>>,
) {
    match &export.declaration {
        Declaration::TSTypeAliasDeclaration(alias) => {
            if alias.id.name == "Props" {
                *props_declaration = Some(PropsDeclaration::Alias(alias.as_ref()));
            }
        }
        Declaration::TSInterfaceDeclaration(interface) => {
            if interface.id.name == "Props" {
                *props_declaration = Some(PropsDeclaration::Interface(interface.as_ref()));
            }
        }
        _ => push(
            diagnostics,
            source,
            path,
            export.span.start as usize,
            "types sidecar must be type-only: value exports are not allowed",
        ),
    }
}

fn visit_named_export(
    export: &ExportNamedDeclaration<'_>,
    source: &str,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !export.export_kind.is_type() {
        push(
            diagnostics,
            source,
            path,
            export.span.start as usize,
            "types sidecar must be type-only: value exports are not allowed",
        );
    }
}

fn visit_export_from_declaration(
    export: &ExportFromDeclaration<'_>,
    source: &str,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !export.export_kind.is_type() {
        push(
            diagnostics,
            source,
            path,
            export.span.start as usize,
            "types sidecar must be type-only: value exports are not allowed",
        );
    }
}

fn extract_declared_props(
    declaration: PropsDeclaration<'_>,
    source: &str,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ComponentProps> {
    match declaration {
        PropsDeclaration::Alias(alias) => {
            if alias.type_parameters.is_some() {
                push(
                    diagnostics,
                    source,
                    path,
                    alias.span.start as usize,
                    "`Props` must be an object type literal with no type parameters",
                );
                return None;
            }
            let TSType::TSTypeLiteral(literal) = &alias.type_annotation else {
                push(
                    diagnostics,
                    source,
                    path,
                    alias.span.start as usize,
                    "`Props` must be an object type literal",
                );
                return None;
            };
            extract_members(literal.as_ref(), source, path, diagnostics)
        }
        PropsDeclaration::Interface(interface) => {
            if !interface.extends.is_empty() || interface.type_parameters.is_some() {
                push(
                    diagnostics,
                    source,
                    path,
                    interface.span.start as usize,
                    "`Props` must be an object type literal with no extends or type parameters",
                );
                return None;
            }
            extract_members(interface.body.as_ref(), source, path, diagnostics)
        }
    }
}

trait Members {
    fn signature_slice(&self) -> &[TSSignature<'_>];
}

impl Members for TSTypeLiteral<'_> {
    fn signature_slice(&self) -> &[TSSignature<'_>] {
        &self.members
    }
}

impl Members for TSInterfaceBody<'_> {
    fn signature_slice(&self) -> &[TSSignature<'_>] {
        &self.body
    }
}

fn extract_members(
    members: &impl Members,
    source: &str,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ComponentProps> {
    let mut props = Vec::new();
    let mut seen = std::collections::BTreeSet::new();

    for member in members.signature_slice() {
        let TSSignature::TSPropertySignature(property) = member else {
            push(
                diagnostics,
                source,
                path,
                member.span().start as usize,
                "unsupported prop signature in `Props`",
            );
            continue;
        };
        let Some(prop) = extract_property(property, source, path, diagnostics, &mut seen) else {
            continue;
        };
        props.push(prop);
    }

    Some(ComponentProps::new(props))
}

fn extract_property(
    property: &TSPropertySignature<'_>,
    source: &str,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
    seen: &mut std::collections::BTreeSet<String>,
) -> Option<ComponentProp> {
    let offset = property.span.start as usize;
    let Some(name) = prop_key(&property.key) else {
        push(
            diagnostics,
            source,
            path,
            offset,
            "unsupported prop key in `Props`",
        );
        return None;
    };

    if !seen.insert(name.clone()) {
        push(
            diagnostics,
            source,
            path,
            offset,
            format!("duplicate prop `{name}` in `Props`"),
        );
    }

    let (type_text, kind) = match &property.type_annotation {
        Some(annotation) => {
            let span = annotation.type_annotation.span();
            let text = source[span.start as usize..span.end as usize]
                .trim()
                .to_string();
            let kind = classify_type(&annotation.type_annotation);
            (text, kind)
        }
        None => ("unknown".to_string(), ComponentPropKind::Any),
    };

    Some(ComponentProp {
        name,
        optional: property.optional,
        type_text,
        kind,
    })
}

fn prop_key(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(literal_text(literal)),
        _ => None,
    }
}

fn classify_type(ty: &TSType<'_>) -> ComponentPropKind {
    match ty {
        TSType::TSStringKeyword(_) => ComponentPropKind::String,
        TSType::TSNumberKeyword(_) => ComponentPropKind::Number,
        TSType::TSBooleanKeyword(_) => ComponentPropKind::Boolean,
        TSType::TSUnionType(union) => {
            let mut values = Vec::new();

            for member in &union.types {
                let Some(value) = string_literal_type(member) else {
                    return ComponentPropKind::Any;
                };
                if !values.contains(&value) {
                    values.push(value);
                }
            }

            ComponentPropKind::StringLiterals(values)
        }
        TSType::TSLiteralType(literal) => match string_literal(literal) {
            Some(value) => ComponentPropKind::StringLiterals(vec![value]),
            None => ComponentPropKind::Any,
        },
        TSType::TSParenthesizedType(parenthesized) => classify_type(&parenthesized.type_annotation),
        _ => ComponentPropKind::Any,
    }
}

fn string_literal_type(ty: &TSType<'_>) -> Option<String> {
    match ty {
        TSType::TSLiteralType(literal) => match &literal.literal {
            TSLiteral::StringLiteral(text) => Some(literal_text(text)),
            _ => None,
        },
        TSType::TSParenthesizedType(parenthesized) => {
            string_literal_type(&parenthesized.type_annotation)
        }
        _ => None,
    }
}

fn string_literal(literal: &oxc_ast::ast::TSLiteralType<'_>) -> Option<String> {
    match &literal.literal {
        TSLiteral::StringLiteral(text) => Some(literal_text(text)),
        _ => None,
    }
}

fn push(
    diagnostics: &mut Vec<Diagnostic>,
    source: &str,
    path: &Path,
    offset: usize,
    message: impl Into<String>,
) {
    let (line, column) = crate::runtime::markdown::line_column_at(source, offset);
    diagnostics.push(Diagnostic::new(path, line, column, message.into()));
}
