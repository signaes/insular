//! Page rendering on `ViewEngine`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::{Diagnostic, PageAnalysis, Props, Template, Value};

use super::{RenderMetadata, ViewEngine, ViewEngineError, metadata_from_nodes};

impl ViewEngine {
    /// Render a page by logical name to an HTML string.
    ///
    /// `name` is the page stem relative to `pages/`, e.g. `"about"` maps to
    /// `pages/about.html` or `pages/about.tsx`. The page is rendered through
    /// the selected layout unless it is a full document or `layout` is
    /// explicitly `Some(None)`. `layout` overrides the configured default
    /// layout when provided.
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
        let (page_relative, page_analysis, defaults) = self.load_page(name)?;
        let page_props = self.page_props(&page_relative, props, &defaults)?;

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
                crate::runtime::diagnostics::ORPHAN_NAMED_SLOT_MESSAGE,
            )]));
        }

        let ctx = insular_core::template::render::Context {
            motion_styles: self.config.motion.styles,
            ..Default::default()
        };

        if layout_conflicts_with_full_document(layout_name.is_some(), &page_analysis.template) {
            return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                &page_relative,
                1,
                1,
                "full-document pages cannot use a layout",
            )]));
        }

        let nodes = if let Some(name) = layout_name {
            let layout = self.layout_template(&page_relative, &name)?;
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

        let nodes = self.with_motion_rule_styles(nodes);
        let meta = metadata_from_nodes(&nodes);
        Ok((nodes, meta))
    }

    fn load_page(
        &self,
        name: &str,
    ) -> Result<(PathBuf, PageAnalysis, BTreeMap<String, Value>), ViewEngineError> {
        let html_relative = PathBuf::from(format!("pages/{name}.html"));
        let tsx_relative = PathBuf::from(format!("pages/{name}.tsx"));
        let (page_relative, page_path) = if let Some(entry) = self.pages.get(&html_relative) {
            (html_relative, entry.source_path.clone())
        } else if let Some(entry) = self.pages.get(&tsx_relative) {
            (tsx_relative, entry.source_path.clone())
        } else {
            return Err(ViewEngineError::NotFound {
                kind: "page",
                name: name.to_string(),
            });
        };
        let source = std::fs::read_to_string(&page_path).map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(
                &page_relative,
                1,
                1,
                format!("cannot read page: {err}"),
            )])
        })?;
        if crate::runtime::paths::is_tsx_source(&page_path) {
            return self.load_tsx_page(&page_relative, &page_path, &source);
        }
        let analysis =
            Template::parse_page_with_aliases(&source, &page_path, &self.config.aliases)?;
        Ok((page_relative, analysis, BTreeMap::new()))
    }

    #[cfg(feature = "site")]
    fn load_tsx_page(
        &self,
        page_relative: &Path,
        page_path: &Path,
        source: &str,
    ) -> Result<(PathBuf, PageAnalysis, BTreeMap<String, Value>), ViewEngineError> {
        let lowered = crate::site::tsx::lower_page(source, page_path, page_relative, &self.root)
            .map_err(ViewEngineError::Diagnostics)?;
        let analysis = match Template::parse_page_with_aliases(
            &lowered.template,
            page_path,
            &self.config.aliases,
        ) {
            Ok(analysis) => analysis,
            Err(err) => {
                let diagnostics = err
                    .diagnostics
                    .into_iter()
                    .map(|diagnostic| {
                        if diagnostic.path == page_path {
                            let mut relocated = Diagnostic::new(
                                page_relative,
                                diagnostic.line,
                                diagnostic.column,
                                diagnostic.message,
                            );
                            relocated.line = lowered.descriptor_line;
                            relocated.column = lowered.descriptor_column;
                            relocated
                        } else {
                            diagnostic
                        }
                    })
                    .collect();
                return Err(ViewEngineError::Diagnostics(diagnostics));
            }
        };
        if !lowered.document && crate::runtime::paths::is_full_document(&analysis.template) {
            return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                page_relative,
                lowered.descriptor_line,
                lowered.descriptor_column,
                "page renders a full document; set `document: true` in definePage",
            )]));
        }
        Ok((page_relative.to_path_buf(), analysis, lowered.defaults))
    }

    #[cfg(not(feature = "site"))]
    fn load_tsx_page(
        &self,
        page_relative: &Path,
        _page_path: &Path,
        _source: &str,
    ) -> Result<(PathBuf, PageAnalysis, BTreeMap<String, Value>), ViewEngineError> {
        Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
            page_relative,
            1,
            1,
            "TSX pages require the `site` feature",
        )]))
    }
}

fn has_orphan_named_slots(layout_name: Option<&String>, has_named_slots: bool) -> bool {
    layout_name.is_none() && has_named_slots
}

fn layout_conflicts_with_full_document(has_layout: bool, template: &Template) -> bool {
    has_layout && crate::runtime::paths::is_full_document(template)
}
