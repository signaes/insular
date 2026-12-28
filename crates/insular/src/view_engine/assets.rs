//! Component asset discovery and island/salt helpers on `ViewEngine`.

use std::path::{Path, PathBuf};

use insular_core::Template;

use super::{SaltUsage, ViewEngine, ViewEngineError};

impl ViewEngine {
    /// Return the CSS and JS sibling paths for a component, if they exist.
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
            js: entry.js_path.clone(),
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
        Ok(crate::runtime::js_view_codegen::generate_view(
            template.analyzed(),
        )?)
    }

    /// Return the CSS and JS sibling paths for an island component.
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
}

/// Paths to a component's co-located CSS and JS siblings.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentAssets {
    /// Absolute path to the optional `.css` sibling.
    pub css: Option<PathBuf>,

    /// Absolute path to the optional `.js` sibling.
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

    /// Generate a `<script>` tag for the JS file, if any.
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
