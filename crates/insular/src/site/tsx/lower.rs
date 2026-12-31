//! TSX to ESM JavaScript lowering with oxc.

use std::fmt;
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::{ImportDeclarationSpecifier, ModuleExportName, Statement};
use oxc_codegen::{Codegen, CodegenOptions, IndentChar};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, SourceType};
use oxc_transformer::{JsxOptions, JsxRuntime, TransformOptions, Transformer, TypeScriptOptions};

/// Errors produced while lowering TSX source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TsxError {
    /// The source could not be parsed.
    Parse(String),
    /// The parsed source could not be transformed to JavaScript.
    Transform(String),
    /// The TSX component manifest could not be extracted.
    Manifest(String),
    /// The TSX render function could not be lowered to a template.
    Template(String),
    /// A TSX component file or directory could not be read.
    Io(String),
}

impl fmt::Display for TsxError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(message) => write!(formatter, "TSX parse error: {message}"),
            Self::Transform(message) => write!(formatter, "TSX transform error: {message}"),
            Self::Manifest(message) => write!(formatter, "TSX manifest error: {message}"),
            Self::Template(message) => write!(formatter, "TSX template error: {message}"),
            Self::Io(message) => write!(formatter, "TSX io error: {message}"),
        }
    }
}

impl std::error::Error for TsxError {}

/// Lower TSX source to ESM JavaScript with classic `h` JSX calls.
///
/// The path determines the source flavour (`.tsx` enables JSX); relative
/// import specifiers are rewritten for the emitted ESM files.
pub fn lower_tsx(source: &str, path: &Path) -> Result<String, TsxError> {
    let source = inline_json_imports(source, path)?;
    let source = source.as_str();
    let allocator = Allocator::default();
    let source_type = if path.extension().and_then(|ext| ext.to_str()) == Some("tsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    };
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.errors.is_empty() {
        return Err(TsxError::Parse(format_errors(&parsed.errors)));
    }

    let mut program = parsed.program;
    let scoping = SemanticBuilder::new()
        .build(&program)
        .semantic
        .into_scoping();
    let options = TransformOptions {
        jsx: JsxOptions {
            runtime: JsxRuntime::Classic,
            pragma: Some("h".to_string()),
            pragma_frag: Some("h.fragment".to_string()),
            ..JsxOptions::default()
        },
        typescript: TypeScriptOptions {
            allow_namespaces: false,
            ..TypeScriptOptions::default()
        },
        ..TransformOptions::default()
    };
    let transformed =
        Transformer::new(&allocator, path, &options).build_with_scoping(scoping, &mut program);
    check_transform_errors(&transformed.errors)?;

    let codegen = CodegenOptions {
        indent_char: IndentChar::Space,
        indent_width: 2,
        ..CodegenOptions::default()
    };
    let code = Codegen::new().with_options(codegen).build(&program).code;
    Ok(rewrite_relative_imports(&code))
}

pub(super) fn check_transform_errors<T: fmt::Display>(errors: &[T]) -> Result<(), TsxError> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(TsxError::Transform(format_errors(errors)))
    }
}

fn format_errors<T: fmt::Display>(errors: &[T]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

pub(super) fn rewrite_relative_imports(code: &str) -> String {
    let mut output = String::with_capacity(code.len() + 32);
    let mut rest = code;
    while let Some(index) = rest.find("from \"") {
        let (before, after_marker) = rest.split_at(index);
        output.push_str(before);
        output.push_str("from \"");
        let after = &after_marker[6..];
        if let Some(end) = after.find('"') {
            let specifier = &after[..end];
            output.push_str(&rewrite_specifier(specifier));
            output.push('"');
            rest = &after[end + 1..];
        } else {
            output.push_str(after);
            rest = "";
        }
    }
    output.push_str(rest);
    output
}

fn rewrite_specifier(specifier: &str) -> String {
    if !specifier.starts_with("./") && !specifier.starts_with("../") {
        return specifier.to_string();
    }
    if specifier.ends_with(".html") {
        return format!("{specifier}.js");
    }
    let last = specifier.rsplit('/').next().unwrap_or(specifier);
    if last.contains('.') {
        specifier.to_string()
    } else {
        format!("{specifier}.js")
    }
}

fn inline_json_imports(source: &str, path: &Path) -> Result<String, TsxError> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    if !parsed.errors.is_empty() {
        return Err(TsxError::Parse(format_errors(&parsed.errors)));
    }
    let mut replacements = Vec::new();
    for statement in &parsed.program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifier = import.source.value.as_str();
        if !specifier.ends_with(".json") {
            continue;
        }
        if !specifier.starts_with("./") && !specifier.starts_with("../") {
            return Err(TsxError::Transform(format!(
                "{}: JSON import `{specifier}` must be a relative path",
                path.display()
            )));
        }
        let json_path = path.parent().unwrap_or(Path::new("")).join(specifier);
        let raw = std::fs::read_to_string(&json_path).map_err(|error| {
            TsxError::Io(format!(
                "cannot read JSON import `{}`: {error}",
                json_path.display()
            ))
        })?;
        insular_core::json::decode(&raw).map_err(|error| {
            TsxError::Transform(format!(
                "{}: invalid JSON import `{specifier}`: {error}",
                path.display()
            ))
        })?;
        let literal = raw.trim();
        let mut declaration = String::new();
        let mut default_local: Option<String> = None;
        let mut named = Vec::new();
        if let Some(specifiers) = &import.specifiers {
            for specifier in specifiers {
                match specifier {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                        default_local = Some(default.local.name.to_string());
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                        declaration
                            .push_str(&format!("const {} = {literal};\n", namespace.local.name));
                    }
                    ImportDeclarationSpecifier::ImportSpecifier(named_specifier) => {
                        let imported = export_name(&named_specifier.imported, source);
                        let local = named_specifier.local.name.to_string();
                        let property = if imported == local {
                            imported
                        } else {
                            format!("{}: {}", json_property_key(&imported), local)
                        };
                        named.push(property);
                    }
                }
            }
        }
        if let Some(local) = &default_local {
            declaration.push_str(&format!("const {local} = {literal};\n"));
        }
        if !named.is_empty() {
            let target = default_local.clone().unwrap_or_else(|| literal.to_string());
            declaration.push_str(&format!("const {{ {} }} = {target};\n", named.join(", ")));
        }
        let span = import.span();
        replacements.push((span.start as usize, span.end as usize, declaration));
    }
    if replacements.is_empty() {
        return Ok(source.to_string());
    }
    let mut output = source.to_string();
    replacements.sort_by_key(|item| std::cmp::Reverse(item.0));
    for (start, end, replacement) in replacements {
        output.replace_range(start..end, &replacement);
    }
    Ok(output)
}

fn export_name(name: &ModuleExportName<'_>, source: &str) -> String {
    match name {
        ModuleExportName::StringLiteral(literal) => literal.value.to_string(),
        _ => source[name.span().start as usize..name.span().end as usize]
            .trim()
            .to_string(),
    }
}

fn json_property_key(name: &str) -> String {
    if !name.is_empty()
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '$'
        })
        && !name
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_digit())
    {
        name.to_string()
    } else {
        format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Return TypeScript literal type declarations for relative JSON imports.
pub fn json_import_types(source: &str, path: &Path) -> Result<Vec<(String, String)>, TsxError> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    if !parsed.errors.is_empty() {
        return Err(TsxError::Parse(format_errors(&parsed.errors)));
    }
    let mut out = Vec::new();
    for statement in &parsed.program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifier = import.source.value.as_str();
        if !specifier.ends_with(".json") {
            continue;
        }
        let json_path = path.parent().unwrap_or(Path::new("")).join(specifier);
        let raw = std::fs::read_to_string(&json_path).map_err(|error| {
            TsxError::Io(format!(
                "cannot read JSON import `{}`: {error}",
                json_path.display()
            ))
        })?;
        let value = insular_core::json::decode(&raw).map_err(|error| {
            TsxError::Transform(format!(
                "{}: invalid JSON import `{specifier}`: {error}",
                path.display()
            ))
        })?;
        out.push((specifier.to_string(), json_type_literal(&value)));
    }
    Ok(out)
}

fn json_type_literal(value: &insular_core::Value) -> String {
    match value {
        insular_core::Value::Null => "null".to_string(),
        insular_core::Value::Bool(flag) => flag.to_string(),
        insular_core::Value::Int(number) => number.to_string(),
        insular_core::Value::Float(number) => number.to_string(),
        insular_core::Value::Str(_) => insular_core::json::encode(value),
        insular_core::Value::List(items) => {
            let parts: Vec<String> = items.iter().map(json_type_literal).collect();
            format!("readonly [{}]", parts.join(", "))
        }
        insular_core::Value::Map(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(key, value)| {
                    let key = if key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                        && !key.chars().next().is_some_and(|c| c.is_ascii_digit())
                    {
                        key.clone()
                    } else {
                        insular_core::json::encode(&insular_core::Value::Str(key.clone().into()))
                    };
                    format!("readonly {}: {}", key, json_type_literal(value))
                })
                .collect();
            format!("{{ {} }}", parts.join("; "))
        }
    }
}
