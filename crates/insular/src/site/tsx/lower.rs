//! TSX to ESM JavaScript lowering with oxc.

use std::fmt;
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions, IndentChar};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{JsxOptions, JsxRuntime, TransformOptions, Transformer};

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
            pragma_frag: Some("h".to_string()),
            ..JsxOptions::default()
        },
        ..TransformOptions::default()
    };
    let transformed =
        Transformer::new(&allocator, path, &options).build_with_scoping(scoping, &mut program);
    if !transformed.errors.is_empty() {
        return Err(TsxError::Transform(format_errors(&transformed.errors)));
    }

    let codegen = CodegenOptions {
        indent_char: IndentChar::Space,
        indent_width: 2,
        ..CodegenOptions::default()
    };
    let code = Codegen::new().with_options(codegen).build(&program).code;
    Ok(rewrite_relative_imports(&code))
}

fn format_errors<T: fmt::Display>(errors: &[T]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

fn rewrite_relative_imports(code: &str) -> String {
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
