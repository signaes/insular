//! Template analyzer and interpreter.

pub mod analyze;
pub mod ast;
pub mod component_config;
pub mod motion;
pub mod prop_schema;
pub mod render;
pub mod salt;

pub use crate::template::analyze::{PageAnalysis, TagNameError, validate_tag_name};
pub use crate::template::ast::{
    AnalyzedSlots, AttrChunk, Attribute, BuiltinComponent, ComponentCall, ComponentDef, Directive,
    Element, Node, TextChunk,
};
pub use crate::template::render::render;

use std::path::Path;

use crate::{Props, Slots, TemplateError};

pub use crate::template::analyze::Aliases;

/// A parsed and analyzed template.
#[derive(Debug, Clone)]
pub struct Template {
    analyzed: ast::Template,
}

impl Template {
    /// Parse a template from a source string.
    pub fn parse(source: &str, origin: &Path) -> Result<Self, TemplateError> {
        Self::parse_with_aliases(source, origin, &Aliases::new())
    }

    /// Parse a template from a source string with global aliases.
    pub fn parse_with_aliases(
        source: &str,
        origin: &Path,
        aliases: &Aliases,
    ) -> Result<Self, TemplateError> {
        let analyzed = analyze::analyze_with_aliases(source, origin, aliases)?;
        Ok(Self { analyzed })
    }

    /// Parse a template from a file.
    pub fn parse_file(path: &Path) -> Result<Self, TemplateError> {
        Self::parse_file_with_aliases(path, &Aliases::new())
    }

    /// Parse a template from a file with global aliases.
    pub fn parse_file_with_aliases(path: &Path, aliases: &Aliases) -> Result<Self, TemplateError> {
        let source = std::fs::read_to_string(path).map_err(|err| {
            TemplateError::new(crate::Diagnostic::new(
                path,
                1,
                1,
                format!("cannot read file: {err}"),
            ))
        })?;

        Self::parse_with_aliases(&source, path, aliases)
    }

    /// Parse a page source string.
    ///
    /// Pages may contain top-level `<template slot="name">` fillers for a
    /// layout; these are extracted into [`PageAnalysis::named_slots`].
    pub fn parse_page(source: &str, origin: &Path) -> Result<PageAnalysis, TemplateError> {
        Self::parse_page_with_aliases(source, origin, &Aliases::new())
    }

    /// Parse a page source string with global aliases.
    pub fn parse_page_with_aliases(
        source: &str,
        origin: &Path,
        aliases: &Aliases,
    ) -> Result<PageAnalysis, TemplateError> {
        analyze::analyze_page_with_aliases(source, origin, aliases)
    }

    /// Parse a page from a file.
    pub fn parse_page_file(path: &Path) -> Result<PageAnalysis, TemplateError> {
        Self::parse_page_file_with_aliases(path, &Aliases::new())
    }

    /// Parse a page from a file with global aliases.
    pub fn parse_page_file_with_aliases(
        path: &Path,
        aliases: &Aliases,
    ) -> Result<PageAnalysis, TemplateError> {
        let source = std::fs::read_to_string(path).map_err(|err| {
            TemplateError::new(crate::Diagnostic::new(
                path,
                1,
                1,
                format!("cannot read file: {err}"),
            ))
        })?;

        Self::parse_page_with_aliases(&source, path, aliases)
    }

    /// Render the template to a list of `mrk` nodes.
    pub fn nodes(&self, props: &Props, slots: &Slots) -> Vec<mrk::Node> {
        let analyzed_slots = AnalyzedSlots::from(slots);
        render::render_nodes(&self.analyzed.roots, props, &analyzed_slots)
    }

    /// Render the template with an explicit function registry.
    pub fn nodes_with_context(
        &self,
        props: &Props,
        slots: &Slots,
        ctx: &render::Context,
    ) -> Vec<mrk::Node> {
        let analyzed_slots = AnalyzedSlots::from(slots);
        render::render_nodes_with_context(&self.analyzed.roots, props, &analyzed_slots, ctx)
    }

    /// Render the template to a string.
    pub fn render(&self, props: &Props, slots: &Slots) -> String {
        let analyzed_slots = AnalyzedSlots::from(slots);
        render::render(&self.analyzed, props, &analyzed_slots)
    }

    /// Render the template to a string with an explicit function registry.
    pub fn render_with_context(
        &self,
        props: &Props,
        slots: &Slots,
        ctx: &render::Context,
    ) -> String {
        let analyzed_slots = AnalyzedSlots::from(slots);
        render::render_with_context(&self.analyzed, props, &analyzed_slots, ctx)
    }

    /// Access the analyzed AST.
    pub fn analyzed(&self) -> &ast::Template {
        &self.analyzed
    }

    /// Inferred prop names, in first-appearance order.
    pub fn props(&self) -> &[String] {
        &self.analyzed.props
    }

    /// Origin path of the template.
    pub fn origin(&self) -> &Path {
        &self.analyzed.origin
    }
}

impl From<ast::Template> for Template {
    fn from(analyzed: ast::Template) -> Self {
        Self { analyzed }
    }
}

impl From<Template> for ast::Template {
    fn from(template: Template) -> Self {
        template.analyzed
    }
}

#[cfg(test)]
mod tests;
