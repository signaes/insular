//! TypeScript-to-JavaScript transpilation using `oxc_transformer`.
//!
//! This module is used at build time to compile sibling `.ts` files for
//! components and islands into the `.js` artifacts served by the browser.
//! It performs a syntactic transpilation (no type checking) and rewrites
//! local `.ts` imports to `.js`.

use std::path::{Path, PathBuf};

use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions, IndentChar};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};

/// Error returned when TypeScript cannot be compiled to JavaScript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TsCompileError {
    /// The source had TypeScript parse errors.
    Parse {
        /// File name used for diagnostics.
        filename: PathBuf,

        /// Formatted parser diagnostics.
        details: String,
    },

    /// The parsed program failed during transformation.
    Transform {
        /// File name used for diagnostics.
        filename: PathBuf,

        /// Formatted transformer diagnostics.
        details: String,
    },
}

impl std::fmt::Display for TsCompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse { filename, details } => {
                write!(f, "parse errors in `{}`: {details}", filename.display())
            }
            Self::Transform { filename, details } => {
                write!(f, "transform errors in `{}`: {details}", filename.display())
            }
        }
    }
}

impl std::error::Error for TsCompileError {}

/// Compile a TypeScript source string into JavaScript.
///
/// `filename` is used only for diagnostic messages. The compilation strips
/// TypeScript types and rewrites sibling `.ts` module specifiers to `.js`.
pub fn compile_typescript_to_javascript(
    source: &str,
    filename: &Path,
) -> Result<String, TsCompileError> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();

    if !parsed.diagnostics.is_empty() {
        return Err(TsCompileError::Parse {
            filename: filename.to_path_buf(),
            details: format!("{:?}", parsed.diagnostics),
        });
    }

    let mut program = parsed.program;
    let scoping = SemanticBuilder::new()
        .build(&program)
        .semantic
        .into_scoping();
    let options = TransformOptions::default();
    let ret =
        Transformer::new(&allocator, filename, &options).build_with_scoping(scoping, &mut program);

    if !ret.diagnostics.is_empty() {
        return Err(TsCompileError::Transform {
            filename: filename.to_path_buf(),
            details: format!("{:?}", ret.diagnostics),
        });
    }

    let options = CodegenOptions {
        indent_char: IndentChar::Space,
        indent_width: 2,
        ..CodegenOptions::default()
    };
    let mut code = Codegen::new().with_options(options).build(&program).code;
    code = code.replace(".ts\"", ".js\"");
    code = code.replace(".ts'", ".js'");
    Ok(code)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn strips_typescript_types() {
        let source = "const x: number = 1;";
        let output = compile_typescript_to_javascript(source, &PathBuf::from("test.ts")).unwrap();
        assert!(output.contains("const x = 1"));
        assert!(!output.contains(": number"));
    }

    #[test]
    fn rewrites_ts_imports_to_js() {
        let source = r#"import { foo } from "./foo.ts"; import { bar } from './bar.ts'; console.log(foo, bar);"#;
        let output = compile_typescript_to_javascript(source, &PathBuf::from("test.ts")).unwrap();
        assert!(output.contains("\"./foo.js\""));
        assert!(output.contains("\"./bar.js\""));
        assert!(!output.contains(".ts"));
    }

    #[test]
    fn reports_parse_errors() {
        let source = "const x = {";
        let err = compile_typescript_to_javascript(source, &PathBuf::from("test.ts")).unwrap_err();
        assert!(err.to_string().contains("parse errors"));
    }

    #[test]
    fn reports_transform_errors_and_displays_them() {
        let source = "namespace N { export let x = 1; }";
        let err = compile_typescript_to_javascript(source, &PathBuf::from("test.ts")).unwrap_err();
        assert!(err.to_string().contains("transform errors"), "{err}");
        let direct = TsCompileError::Transform {
            filename: PathBuf::from("a.ts"),
            details: "bad".to_string(),
        };
        assert_eq!(direct.to_string(), "transform errors in `a.ts`: bad");
    }
}
