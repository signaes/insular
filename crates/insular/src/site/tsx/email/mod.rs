//! Compilation of TSX email components and templates into Insular templates.
//!
//! Email TSX reuses the site TSX template lowering and semantic checks under a
//! static, email-safe contract: `defineEmail` descriptors and built-in
//! `email-*` components (direct tags or `@insular/email` imports), local
//! `.tsx`/`.html` components, props, slots, conditionals and `.map()` lists.
//! Browser-only features are rejected with located diagnostics.

mod validate;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

use insular_core::Diagnostic;

use self::validate::LocalImport;
use super::template::{LowerMode, lower_template_with};
use super::typecheck::typecheck_email_source;

/// Specifier for the email authoring contract module.
pub(super) const EMAIL_SPECIFIER: &str = validate::EMAIL_SPECIFIER;

/// A compiled TSX email entry and its reachable local TSX components.
///
/// `template` is the lowered Insular template for the entry document and
/// `components` maps resolved local `.tsx` component paths to their lowered,
/// precompiled templates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledEmailTsx {
    /// Lowered Insular template for the entry module.
    pub template: String,
    /// Lowered templates for reachable local `.tsx` components by path.
    pub components: BTreeMap<PathBuf, String>,
}

/// Compile a TSX email template or component using the email-safe subset.
///
/// `builtins` lists the built-in `email-*` tags (for example `email-button`)
/// that may be used directly or imported as named exports from
/// `@insular/email`. All diagnostics are collected and returned together in
/// deterministic file/source order.
pub fn compile_email_tsx(
    source: &str,
    path: &Path,
    builtins: &[&str],
) -> Result<CompiledEmailTsx, Vec<Diagnostic>> {
    let key = path.to_path_buf();
    let mut compiler = Compiler {
        builtins,
        visiting: BTreeSet::new(),
        seen: BTreeSet::new(),
        done: BTreeMap::new(),
        diagnostics: Vec::new(),
    };
    compiler.seen.insert(key.clone());
    compiler.visiting.insert(key.clone());
    let main = compiler.compile_one(source, path);
    compiler.visiting.remove(&key);
    compiler.done.remove(&key);
    match main {
        Some(template) if compiler.diagnostics.is_empty() => Ok(CompiledEmailTsx {
            template,
            components: compiler.done,
        }),
        Some(_) | None => Err(compiler.diagnostics),
    }
}

struct Compiler<'a> {
    builtins: &'a [&'a str],
    visiting: BTreeSet<PathBuf>,
    seen: BTreeSet<PathBuf>,
    done: BTreeMap<PathBuf, String>,
    diagnostics: Vec<Diagnostic>,
}

impl Compiler<'_> {
    fn compile_one(&mut self, source: &str, path: &Path) -> Option<String> {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
        if !parsed.errors.is_empty() {
            for error in &parsed.errors {
                let offset = error
                    .labels
                    .as_ref()
                    .and_then(|labels| labels.first())
                    .map(|label| label.offset())
                    .unwrap_or(0);
                push_diagnostic(
                    &mut self.diagnostics,
                    diag(path, source, offset, format!("TSX parse error: {error}")),
                );
            }
            return None;
        }

        let start = self.diagnostics.len();
        let validation = validate::validate(source, &parsed.program, path, self.builtins);
        for diagnostic in validation.diagnostics {
            push_diagnostic(&mut self.diagnostics, diagnostic);
        }
        for diagnostic in typecheck_email_source(source, path, self.builtins) {
            push_diagnostic(&mut self.diagnostics, diagnostic);
        }
        let own_ok = self.diagnostics.len() == start;

        for LocalImport {
            path: import_path,
            offset,
        } in validation.imports
        {
            self.compile_import(source, path, import_path, offset);
        }

        if !own_ok {
            return None;
        }

        match lower_template_with(
            source,
            path,
            LowerMode {
                descriptor: "defineEmail",
                email_builtins: Some(self.builtins),
            },
        ) {
            Ok(template) => Some(format!("{}{}", builtin_links(self.builtins), template)),
            Err(error) => {
                push_diagnostic(
                    &mut self.diagnostics,
                    Diagnostic::new(path, 1, 1, error.to_string()),
                );
                None
            }
        }
    }

    fn compile_import(&mut self, source: &str, path: &Path, import_path: PathBuf, offset: usize) {
        let key = import_path.clone();
        if self.visiting.contains(&key) {
            push_diagnostic(
                &mut self.diagnostics,
                diag(
                    path,
                    source,
                    offset,
                    format!(
                        "cyclic TSX email component import `{}`",
                        import_path.display()
                    ),
                ),
            );
            return;
        }
        if !self.seen.insert(key.clone()) {
            return;
        }
        let child = match std::fs::read_to_string(&import_path) {
            Ok(child) => child,
            Err(error) => {
                push_diagnostic(
                    &mut self.diagnostics,
                    diag(
                        path,
                        source,
                        offset,
                        format!(
                            "cannot read component import `{}`: {error}",
                            import_path.display()
                        ),
                    ),
                );
                return;
            }
        };
        self.visiting.insert(key.clone());
        let compiled = self.compile_one(&child, &import_path);
        self.visiting.remove(&key);
        if let Some(template) = compiled {
            self.done.insert(key, template);
        }
    }
}

/// Compute the `@insular/email` named export for a built-in tag.
pub(super) fn builtin_export_name(tag: &str) -> String {
    let mut output = String::new();
    for part in tag.split('-') {
        for (index, character) in part.chars().enumerate() {
            if index == 0 {
                output.push(character.to_ascii_uppercase());
            } else {
                output.push(character);
            }
        }
    }
    output
}

pub(super) fn is_builtin_export(imported: &str, builtins: &[&str]) -> bool {
    builtins
        .iter()
        .any(|tag| builtin_export_name(tag) == imported)
}

fn builtin_links(builtins: &[&str]) -> String {
    let mut links = String::new();
    for tag in builtins {
        let _ = write!(links, "<link rel=\"insular-import\" href=\"{tag}\">");
    }
    links
}

fn diag(path: &Path, source: &str, offset: usize, message: impl Into<String>) -> Diagnostic {
    let (line, column) = crate::runtime::markdown::line_column_at(source, offset);
    Diagnostic::new(path, line, column, message)
}

fn push_diagnostic(diagnostics: &mut Vec<Diagnostic>, diagnostic: Diagnostic) {
    let core = strip_prefix(&diagnostic.message);
    let present = diagnostics.iter().any(|existing| {
        let existing_core = strip_prefix(&existing.message);
        existing.path == diagnostic.path
            && (existing_core == core
                || existing_core.contains(core)
                || core.contains(existing_core))
    });
    if !present {
        diagnostics.push(diagnostic);
    }
}

fn strip_prefix(message: &str) -> &str {
    message
        .trim_start_matches("TSX parse error: ")
        .trim_start_matches("TSX transform error: ")
        .trim_start_matches("TSX manifest error: ")
        .trim_start_matches("TSX template error: ")
        .trim_start_matches("TSX io error: ")
        .trim_start_matches("TSX import error: ")
        .trim_start_matches("TSX eval error: ")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
