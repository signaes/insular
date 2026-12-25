//! Markdown content page rendering on `ViewEngine`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use insular_core::{Diagnostic, Props, Template};

use super::{RenderMetadata, ViewEngine, ViewEngineError, metadata_from_nodes};

impl ViewEngine {
    /// Render a markdown content page by logical name to an HTML string.
    ///
    /// `name` is the content stem relative to `content/`, e.g. `"blog/hello"`
    /// maps to `content/blog/hello.md`. Frontmatter and the optional
    /// `content/<name>.json` sidecar are merged into props. The rendered body
    /// is available as `page.content` (HTML) and `page.markdown` (raw).
    pub fn render_content(
        &self,
        name: &str,
        props: &Props,
        layout: Option<Option<&str>>,
    ) -> Result<String, ViewEngineError> {
        let (html, _) = self.render_content_with_metadata(name, props, layout)?;
        Ok(html)
    }

    /// Render a markdown content page by logical name and also report
    /// client-side asset requirements.
    pub fn render_content_with_metadata(
        &self,
        name: &str,
        props: &Props,
        layout: Option<Option<&str>>,
    ) -> Result<(String, RenderMetadata), ViewEngineError> {
        let (nodes, meta) = self.render_content_nodes_with_metadata(name, props, layout)?;
        Ok((crate::render_nodes(&nodes), meta))
    }

    /// Render a markdown content page by logical name to a list of `mrk::Node`.
    pub fn render_content_nodes(
        &self,
        name: &str,
        props: &Props,
        layout: Option<Option<&str>>,
    ) -> Result<Vec<mrk::Node>, ViewEngineError> {
        let (nodes, _) = self.render_content_nodes_with_metadata(name, props, layout)?;
        Ok(nodes)
    }

    /// Render a markdown content page by logical name to a list of `mrk::Node`
    /// and also report client-side asset requirements.
    pub fn render_content_nodes_with_metadata(
        &self,
        name: &str,
        props: &Props,
        layout: Option<Option<&str>>,
    ) -> Result<(Vec<mrk::Node>, RenderMetadata), ViewEngineError> {
        let content_relative = PathBuf::from(format!("content/{name}.md"));
        let content_path = self.root.join(&content_relative);

        if !content_path.is_file() {
            return Err(ViewEngineError::NotFound {
                kind: "content",
                name: name.to_string(),
            });
        }

        let source = std::fs::read_to_string(&content_path).map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(
                &content_relative,
                1,
                1,
                format!("cannot read content page: {err}"),
            )])
        })?;

        let parsed =
            crate::runtime::markdown::parse(&source, &content_relative).map_err(|err| {
                ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    &content_relative,
                    err.line,
                    err.column,
                    err.message,
                )])
            })?;

        let (content_props, layout_from_sidecar) =
            self.content_props(&content_relative, &parsed, props)?;

        let layout_name: Option<String> = match layout {
            Some(Some(name)) => Some(String::from(name)),
            Some(None) => None,
            None => match layout_from_sidecar {
                Some(Some(name)) => Some(name),
                Some(None) => None,
                None => self.config.layout.clone(),
            },
        };

        let ctx = insular_core::template::render::Context::default();

        let body_nodes = mrk_parse_html::parse_fragment(&parsed.body_html)
            .map_err(|err| {
                ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    &content_relative,
                    1,
                    1,
                    format!("markdown HTML error: {err}"),
                )])
            })?
            .iter()
            .map(mrk_parse_html::to_mrk)
            .collect::<Vec<_>>();

        let nodes = if let Some(name) = layout_name {
            let layout_path = self.root.join("layouts").join(format!("{name}.html"));
            let layout = match Template::parse_file_with_aliases(&layout_path, &self.config.aliases)
            {
                Ok(layout) => layout,
                Err(err) => {
                    let mut diagnostics = vec![Diagnostic::new(
                        &content_relative,
                        1,
                        1,
                        format!("missing layout `{name}` at `{}`", layout_path.display()),
                    )];
                    diagnostics.extend(err.diagnostics);
                    return Err(ViewEngineError::Diagnostics(diagnostics));
                }
            };

            let slots = insular_core::Slots {
                default: body_nodes,
                named: BTreeMap::new(),
            };
            layout.nodes_with_context(&content_props, &slots, &ctx)
        } else {
            body_nodes
        };

        let meta = metadata_from_nodes(&nodes);
        Ok((nodes, meta))
    }
}
