//! Analyzer state, import stack, diagnostics, and branch-state validation.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::Diagnostic;
use crate::template::ast::{ComponentDef, Node, Template};

use super::Aliases;
use super::import::ImportStack;

/// Origin location of the first successful import for a tag.
///
/// Used to report both conflicting imports when a duplicate tag is imported.
#[derive(Debug, Clone)]
pub(super) struct ImportOrigin {
    /// File containing the first import.
    pub(super) path: PathBuf,

    /// One-based line number of the first import.
    pub(super) line: usize,

    /// One-based column number of the first import.
    pub(super) column: usize,
}

pub(super) struct Analyzer<'a, 's> {
    pub(super) origin: PathBuf,
    pub(super) source_map: mrk_parse_html::SourceMap<'a>,
    pub(super) imports: BTreeMap<String, Rc<ComponentDef>>,
    /// Origin location of the first successful import for each tag.
    pub(super) import_origins: BTreeMap<String, ImportOrigin>,
    pub(super) roots: Vec<Node>,
    pub(super) diagnostics: Vec<Diagnostic>,
    pub(super) prop_names: Vec<String>,
    pub(super) named_slots: BTreeMap<String, Vec<Node>>,
    /// Cache for versioned component definitions keyed by (root, version).
    pub(super) versioned_defs: BTreeMap<(PathBuf, String), Rc<ComponentDef>>,
    /// Import stack for detecting cycles across versioned component loads.
    pub(super) stack: &'s mut ImportStack,
    /// Global aliases for component imports, resolved to absolute paths.
    pub(super) aliases: Aliases,
}

/// Tracks whether the current sibling element is part of an `:if`/`:else-if`/`:else` chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BranchState {
    /// No conditional branch is open.
    None,
    /// The previous sibling opened an `:if` branch.
    If,
    /// The previous sibling opened an `:else-if` branch.
    ElseIf,
    /// The previous sibling opened an `:else` branch, which must end the chain.
    Else,
}

impl<'a, 's> Analyzer<'a, 's> {
    pub(super) fn new(
        source: &'a str,
        origin: &Path,
        stack: &'s mut ImportStack,
        aliases: &Aliases,
    ) -> Self {
        Self {
            origin: origin.to_path_buf(),
            source_map: mrk_parse_html::SourceMap::new(source),
            imports: BTreeMap::new(),
            import_origins: BTreeMap::new(),
            roots: Vec::new(),
            diagnostics: Vec::new(),
            prop_names: Vec::new(),
            named_slots: BTreeMap::new(),
            versioned_defs: BTreeMap::new(),
            stack,
            aliases: aliases.clone(),
        }
    }

    pub(super) fn finish(mut self) -> Template {
        self.collect_prop_names();

        Template {
            origin: self.origin,
            roots: self.roots,
            imports: self.imports,
            props: self.prop_names,
        }
    }

    pub(super) fn validate_branch_state(&mut self, node: &Node, state: BranchState) -> BranchState {
        let Node::Element(el) = node else {
            return BranchState::None;
        };

        if el.has_directive("else") {
            self.require_branch_predecessor(node, state, "`:else` must follow `:if` or `:else-if`");
            return BranchState::Else;
        }

        if el.has_directive("else-if") {
            self.require_branch_predecessor(
                node,
                state,
                "`:else-if` must follow `:if` or `:else-if`",
            );
            return BranchState::ElseIf;
        }

        if el.has_directive("if") {
            return BranchState::If;
        }

        BranchState::None
    }

    fn require_branch_predecessor(&mut self, node: &Node, state: BranchState, message: &str) {
        if matches!(state, BranchState::If | BranchState::ElseIf) {
            return;
        }

        self.diagnostics
            .push(self.diagnostic_at_node(node, message));
    }

    fn diagnostic_at_node(&self, node: &Node, message: &str) -> Diagnostic {
        let span = node_span(node);
        let position = self.source_map.line_column(span.start());
        let (line, column) = (position.line, position.column);
        Diagnostic::new(&self.origin, line, column, message)
    }

    /// Compute the origin location of the current import element.
    pub(super) fn import_origin(&self, el: &mrk_parse_html::Element) -> ImportOrigin {
        let position = self.source_map.line_column(el.span.start());
        let (line, column) = (position.line, position.column);
        ImportOrigin {
            path: self.origin.clone(),
            line,
            column,
        }
    }

    /// Report a duplicate import if `tag` has already been registered.
    ///
    /// Returns `true` when a duplicate was found and a diagnostic was emitted.
    pub(super) fn report_duplicate_import(
        &mut self,
        el: &mrk_parse_html::Element,
        tag: &str,
    ) -> bool {
        let Some(first) = self.import_origins.get(tag) else {
            return false;
        };

        let position = self.source_map.line_column(el.span.start());
        let (line, column) = (position.line, position.column);
        self.diagnostics.push(Diagnostic::new(
            &self.origin,
            line,
            column,
            format!(
                "duplicate import for tag `{tag}`: first imported at {}:{}:{}",
                first.path.display(),
                first.line,
                first.column
            ),
        ));
        true
    }

    pub(super) fn diagnostic(&self, span: &mrk_parse_html::Span, message: &str) -> Diagnostic {
        let position = self.source_map.line_column(span.start());
        let (line, column) = (position.line, position.column);
        Diagnostic::new(&self.origin, line, column, message)
    }
}

fn node_span(_node: &Node) -> mrk_parse_html::Span {
    // The analyzed AST does not carry source spans, so we return an empty span.
    // Diagnostic line/column therefore falls back to (1, 1) for these checks.
    mrk_parse_html::Span::new(0, 0)
}
