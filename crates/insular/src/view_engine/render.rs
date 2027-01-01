//! Component and arbitrary-file rendering on `ViewEngine`.

use std::path::Path;

use insular_core::{Props, Template};

use super::{RenderMetadata, ViewEngine, ViewEngineError, metadata_from_nodes};

impl ViewEngine {
    /// Render a component by tag name to an HTML string.
    ///
    /// The component is discovered from `components/` and its imports are
    /// resolved relative to the component file or against configured aliases.
    pub fn render(&self, tag: &str, props: &Props) -> Result<String, ViewEngineError> {
        let (html, _) = self.render_with_metadata(tag, props)?;
        Ok(html)
    }

    /// Render a component by tag name and also report client-side asset
    /// requirements.
    pub fn render_with_metadata(
        &self,
        tag: &str,
        props: &Props,
    ) -> Result<(String, RenderMetadata), ViewEngineError> {
        let (nodes, meta) = self.render_nodes_with_metadata(tag, props)?;
        Ok((crate::render_nodes(&nodes), meta))
    }

    /// Render a component by tag name to a list of `mrk::Node`.
    pub fn render_nodes(
        &self,
        tag: &str,
        props: &Props,
    ) -> Result<Vec<mrk::Node>, ViewEngineError> {
        let (nodes, _) = self.render_nodes_with_metadata(tag, props)?;
        Ok(nodes)
    }

    /// Render a component by tag name to a list of `mrk::Node` and also
    /// report client-side asset requirements.
    pub fn render_nodes_with_metadata(
        &self,
        tag: &str,
        props: &Props,
    ) -> Result<(Vec<mrk::Node>, RenderMetadata), ViewEngineError> {
        let entry = self
            .components
            .get(tag)
            .ok_or_else(|| ViewEngineError::NotFound {
                kind: "component",
                name: tag.to_string(),
            })?;

        let template = Template::parse_file_with_aliases(&entry.html_path, &self.config.aliases)?;
        let ctx = insular_core::template::render::Context {
            motion_styles: self.config.motion.styles,
            ..Default::default()
        };
        let nodes = template.nodes_with_context(props, &insular_core::Slots::default(), &ctx);
        let meta = metadata_from_nodes(&nodes);
        Ok((nodes, meta))
    }

    /// Render an arbitrary template file to an HTML string.
    ///
    /// Imports inside the file resolve relative to the file or against
    /// configured aliases.
    pub fn render_file(&self, path: &Path, props: &Props) -> Result<String, ViewEngineError> {
        let (html, _) = self.render_file_with_metadata(path, props)?;
        Ok(html)
    }

    /// Render an arbitrary template file and also report client-side asset
    /// requirements.
    pub fn render_file_with_metadata(
        &self,
        path: &Path,
        props: &Props,
    ) -> Result<(String, RenderMetadata), ViewEngineError> {
        let (nodes, meta) = self.render_file_nodes_with_metadata(path, props)?;
        Ok((crate::render_nodes(&nodes), meta))
    }

    /// Render an arbitrary template file to a list of `mrk::Node`.
    pub fn render_file_nodes(
        &self,
        path: &Path,
        props: &Props,
    ) -> Result<Vec<mrk::Node>, ViewEngineError> {
        let (nodes, _) = self.render_file_nodes_with_metadata(path, props)?;
        Ok(nodes)
    }

    /// Render an arbitrary template file to a list of `mrk::Node` and also
    /// report client-side asset requirements.
    pub fn render_file_nodes_with_metadata(
        &self,
        path: &Path,
        props: &Props,
    ) -> Result<(Vec<mrk::Node>, RenderMetadata), ViewEngineError> {
        let template = Template::parse_file_with_aliases(path, &self.config.aliases)?;
        let ctx = insular_core::template::render::Context {
            motion_styles: self.config.motion.styles,
            ..Default::default()
        };
        let nodes = template.nodes_with_context(props, &insular_core::Slots::default(), &ctx);
        let nodes = self.with_motion_rule_styles(nodes);
        let meta = metadata_from_nodes(&nodes);
        Ok((nodes, meta))
    }
}
