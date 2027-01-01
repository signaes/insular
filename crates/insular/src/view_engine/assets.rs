//! Component asset discovery and island/salt helpers on `ViewEngine`.

use std::path::{Path, PathBuf};

use insular_core::Template;

use super::{MotionUsage, SaltUsage, ViewEngine, ViewEngineError};
use crate::runtime::config::MotionStyleMode;

impl ViewEngine {
    /// Return the CSS and script sibling paths for a component, if they exist.
    ///
    /// `.ts` wins over `.js` when both exist. A returned `.ts` path is the
    /// script source the build compiles, not compiled JavaScript.
    pub fn component_assets(&self, tag: &str) -> Result<ComponentAssets, ViewEngineError> {
        let entry = self
            .components
            .get(tag)
            .ok_or_else(|| ViewEngineError::NotFound {
                kind: "component",
                name: tag.to_string(),
            })?;

        Ok(ComponentAssets {
            css: entry.css_path.clone(),
            js: entry
                .script
                .as_ref()
                .map(|sibling| sibling.path().to_path_buf()),
        })
    }

    /// Generate a client-side `view.js` module for an island component.
    ///
    /// The source of truth for the markup is the component's `.html` template;
    /// this helper turns that template into a JavaScript view function used by
    /// the island runtime.
    pub fn island_view_js(&self, tag: &str) -> Result<String, ViewEngineError> {
        let entry = self
            .components
            .get(tag)
            .ok_or_else(|| ViewEngineError::NotFound {
                kind: "component",
                name: tag.to_string(),
            })?;

        let template = Template::parse_file_with_aliases(&entry.html_path, &self.config.aliases)?;
        Ok(crate::runtime::js_view_codegen::generate_view_with_mode(
            template.analyzed(),
            self.config.motion.styles,
        )?)
    }

    /// Return the CSS and script sibling paths for an island component.
    ///
    /// `.ts` wins over `.js` when both exist. A returned `.ts` path is the
    /// script source the build compiles, not compiled JavaScript.
    pub fn island_assets(&self, tag: &str) -> Result<ComponentAssets, ViewEngineError> {
        let entry = self
            .components
            .get(tag)
            .ok_or_else(|| ViewEngineError::NotFound {
                kind: "component",
                name: tag.to_string(),
            })?;

        let (css, js) = crate::runtime::island_assets::island_sibling_assets(&entry.html_path);
        let js_path = js.map(|sibling| sibling.path().to_path_buf());

        Ok(ComponentAssets { css, js: js_path })
    }

    /// Generate a tree-shaken salt bundle for the requested usage.
    ///
    /// Returns the same bundle body the static build writes to
    /// `salt-<hash>.js` (see [`crate::salt_assets::bundle_name`]). An empty
    /// usage produces an empty string; pages without salt load no script.
    pub fn salt_bundle(&self, usage: &SaltUsage) -> String {
        crate::runtime::salt_assets::generate_bundle(usage)
    }

    /// Emit per-response motion declaration rules for page rendering.
    ///
    /// Dynamic hosts cannot precompute a static per-page stylesheet asset, so
    /// stylesheet-mode pages carry a `<style data-insular-motion-rules>` block
    /// generated from the rendered motion elements. Inline mode returns the
    /// nodes unchanged.
    pub(crate) fn with_motion_rule_styles(&self, nodes: Vec<mrk::Node>) -> Vec<mrk::Node> {
        if self.config.motion.styles != MotionStyleMode::Stylesheet {
            return nodes;
        }

        let styles = crate::runtime::motion_assets::collect_styles_from_nodes(&nodes);
        crate::runtime::motion_assets::inject_motion_rule_styles_nodes(&nodes, &styles)
    }

    /// Generate a tree-shaken motion bundle for the requested usage.
    ///
    /// Returns the same bundle body the static build writes to
    /// `motion-<hash>.js` (see [`crate::motion_assets::bundle_name`]). An empty
    /// usage produces an empty string; pages without motion load no script.
    pub fn motion_bundle(&self, usage: &MotionUsage) -> String {
        crate::runtime::motion_assets::generate_bundle(usage)
    }
}

/// Paths to a component's co-located CSS and script siblings.
///
/// The `js` path is the script source found next to the template: `.ts` wins
/// over `.js` when both exist. A `.ts` path is not compiled JavaScript; the
/// static build compiles it, and a runtime host must compile it (or map it to
/// the compiled asset) before serving it to a browser.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentAssets {
    /// Absolute path to the optional `.css` sibling.
    pub css: Option<PathBuf>,

    /// Absolute path to the optional `.js` or `.ts` script source sibling.
    pub js: Option<PathBuf>,
}

impl ComponentAssets {
    /// Generate a `<link>` tag for the CSS file, if any.
    ///
    /// `url_for` converts an absolute path to the URL the server will serve
    /// the asset from.
    pub fn link_tag<F>(&self, url_for: F) -> Option<String>
    where
        F: FnOnce(&Path) -> String,
    {
        self.css.as_ref().map(|path| {
            let url = url_for(path);
            format!(r#"<link rel="stylesheet" href="{url}">"#)
        })
    }

    /// Generate a `<script>` tag for the script sibling, if any.
    ///
    /// `url_for` receives the source path. When that path is `.ts`, it is the
    /// TypeScript source, not compiled JavaScript: the caller must map it to
    /// the compiled `.js` URL (for example the hashed asset emitted by the
    /// static build) rather than serving the source directly.
    pub fn script_tag<F>(&self, url_for: F) -> Option<String>
    where
        F: FnOnce(&Path) -> String,
    {
        self.js.as_ref().map(|path| {
            let url = url_for(path);
            format!(r#"<script type="module" src="{url}"></script>"#)
        })
    }
}
