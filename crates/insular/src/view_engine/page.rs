//! Page rendering on `ViewEngine`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use insular_core::{Diagnostic, Props, Template};

use super::{RenderMetadata, ViewEngine, ViewEngineError, metadata_from_nodes};

impl ViewEngine {
    /// Render a page by logical name to an HTML string.
    ///
    /// `name` is the page stem relative to `pages/`, e.g. `"about"` maps to
    /// `pages/about.html`. The page is rendered through the selected layout
    /// unless it is a full document or `layout` is explicitly `Some(None)`.
    /// `layout` overrides the configured default layout when provided.
    pub fn render_page(
        &self,
        name: &str,
        props: &Props,
        layout: Option<Option<&str>>,
    ) -> Result<String, ViewEngineError> {
        let (html, _) = self.render_page_with_metadata(name, props, layout)?;
        Ok(html)
    }

    /// Render a page by logical name and also report client-side asset
    /// requirements.
    pub fn render_page_with_metadata(
        &self,
        name: &str,
        props: &Props,
        layout: Option<Option<&str>>,
    ) -> Result<(String, RenderMetadata), ViewEngineError> {
        let (nodes, meta) = self.render_page_nodes_with_metadata(name, props, layout)?;
        Ok((crate::render_nodes(&nodes), meta))
    }

    /// Render a page by logical name to a list of `mrk::Node`.
    pub fn render_page_nodes(
        &self,
        name: &str,
        props: &Props,
        layout: Option<Option<&str>>,
    ) -> Result<Vec<mrk::Node>, ViewEngineError> {
        let (nodes, _) = self.render_page_nodes_with_metadata(name, props, layout)?;
        Ok(nodes)
    }

    /// Render a page by logical name to a list of `mrk::Node` and also
    /// report client-side asset requirements.
    pub fn render_page_nodes_with_metadata(
        &self,
        name: &str,
        props: &Props,
        layout: Option<Option<&str>>,
    ) -> Result<(Vec<mrk::Node>, RenderMetadata), ViewEngineError> {
        let page_relative = PathBuf::from(format!("pages/{name}.html"));
        let page_path = self.root.join(&page_relative);

        if !page_path.is_file() {
            return Err(ViewEngineError::NotFound {
                kind: "page",
                name: name.to_string(),
            });
        }

        let source = std::fs::read_to_string(&page_path).map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(
                &page_relative,
                1,
                1,
                format!("cannot read page: {err}"),
            )])
        })?;

        let page_analysis =
            Template::parse_page_with_aliases(&source, &page_path, &self.config.aliases)?;

        let page_props = self.page_props(&page_relative, props)?;

        let layout_name: Option<String> = match layout {
            Some(Some(name)) => Some(String::from(name)),
            Some(None) => None,
            None => self.config.layout.clone(),
        };

        if has_orphan_named_slots(layout_name.as_ref(), !page_analysis.named_slots.is_empty()) {
            return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                &page_relative,
                1,
                1,
                "page has top-level `<template slot=\"...\">` but no layout is selected",
            )]));
        }

        let ctx = insular_core::template::render::Context::default();

        if layout_conflicts_with_full_document(layout_name.is_some(), &page_analysis.template) {
            return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                &page_relative,
                1,
                1,
                "full-document pages cannot use a layout",
            )]));
        }

        let nodes = if let Some(name) = layout_name {
            let layout_path = self.root.join("layouts").join(format!("{name}.html"));
            let layout = match Template::parse_file_with_aliases(&layout_path, &self.config.aliases)
            {
                Ok(layout) => layout,
                Err(err) => {
                    let mut diagnostics = vec![Diagnostic::new(
                        &page_relative,
                        1,
                        1,
                        format!("missing layout `{name}` at `{}`", layout_path.display()),
                    )];
                    diagnostics.extend(err.diagnostics);
                    return Err(ViewEngineError::Diagnostics(diagnostics));
                }
            };

            let body = page_analysis.template.nodes_with_context(
                &page_props,
                &insular_core::Slots::default(),
                &ctx,
            );
            let mut named = BTreeMap::new();

            for name in page_analysis.named_slots.keys() {
                named.insert(
                    name.clone(),
                    page_analysis.named_slot_nodes_with_context(name, &page_props, &ctx),
                );
            }
            let slots = insular_core::Slots {
                default: body,
                named,
            };
            layout.nodes_with_context(&page_props, &slots, &ctx)
        } else {
            page_analysis.template.nodes_with_context(
                &page_props,
                &insular_core::Slots::default(),
                &ctx,
            )
        };

        let meta = metadata_from_nodes(&nodes);
        Ok((nodes, meta))
    }
}

fn has_orphan_named_slots(layout_name: Option<&String>, has_named_slots: bool) -> bool {
    layout_name.is_none() && has_named_slots
}

fn layout_conflicts_with_full_document(has_layout: bool, template: &Template) -> bool {
    has_layout && crate::runtime::paths::is_full_document(template)
}
