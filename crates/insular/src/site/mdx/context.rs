//! Shared lowering context for MDX source.

use std::collections::BTreeMap;
use std::path::Path;

use insular_core::{Diagnostic, Value};

use crate::runtime::markdown::line_column_at;

use super::imports::ImportTable;

/// Context shared while lowering one MDX body.
pub(crate) struct LowerCtx<'a> {
    pub(crate) path: &'a Path,
    pub(crate) source: &'a str,
    pub(crate) imports: &'a ImportTable,
    pub(crate) mapping: &'a BTreeMap<String, String>,
    pub(crate) defaults: &'a BTreeMap<String, Value>,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

impl<'a> LowerCtx<'a> {
    /// Create a lowering context.
    pub(crate) fn new(
        path: &'a Path,
        source: &'a str,
        imports: &'a ImportTable,
        mapping: &'a BTreeMap<String, String>,
        defaults: &'a BTreeMap<String, Value>,
    ) -> Self {
        Self {
            path,
            source,
            imports,
            mapping,
            defaults,
            diagnostics: Vec::new(),
        }
    }

    /// Convert an AST span start plus a wrapper delta to a source byte offset.
    pub(crate) fn source_offset(&self, span_start: usize, delta: isize) -> usize {
        let raw = span_start as isize + delta;
        let clamped = raw.max(0) as usize;
        clamped.min(self.source.len())
    }

    /// Record a diagnostic located at a source byte offset.
    pub(crate) fn error_at(&mut self, offset: usize, message: impl Into<String>) {
        let (line, column) = line_column_at(self.source, offset);
        self.diagnostics
            .push(Diagnostic::new(self.path, line, column, message.into()));
    }
}
