//! The loaded site model.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::{Diagnostic, Value};

use super::SiteError;
use super::collections::parse_collections;
use crate::site::config::SiteConfig;
use crate::site::index::SiteIndex;
use crate::site::props::PropError;

/// A loaded site ready to check or build.
pub struct Site {
    pub(super) root: PathBuf,
    pub(super) config: SiteConfig,
    pub(super) index: SiteIndex,
    pub(super) collections: BTreeMap<String, Vec<Value>>,
    pub(super) markdown_component_diagnostics: Vec<Diagnostic>,
    pub(super) component_sidecar_diagnostics: Vec<Diagnostic>,
}

impl Site {
    /// The site root directory.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Load a site from a root directory.
    pub fn load(root: &Path) -> Result<Self, SiteError> {
        let mut config = crate::site::config::load(root)?;
        let components_root = root.join("components");
        let (aliases, component_sidecar_diagnostics) =
            crate::site::types_sidecar::load_sidecars(root, &components_root, config.aliases);
        config.aliases = aliases;
        if components_root.is_dir()
            && let Ok(compiled) =
                crate::site::tsx::compile_components_in_site(&components_root, root)
        {
            for component in compiled {
                config.aliases = config
                    .aliases
                    .with_precompiled(component.source.clone(), component.template);
                if let Some(state) = &component.manifest.state {
                    config.aliases = config.aliases.with_precompiled_state(
                        component.source,
                        state.initial.to_template_value(),
                    );
                }
            }
        }
        let out_dir = root.join(&config.out);
        let (aliases, markdown_component_diagnostics) =
            crate::site::mdx::precompile_components(root, config.aliases.clone(), &out_dir);
        config.aliases = aliases;
        let index = crate::site::index::index(root)?;
        let collections = parse_collections(root, &index, config.url_style, &config.site)?;

        Ok(Self {
            root: root.to_path_buf(),
            config,
            index,
            collections,
            markdown_component_diagnostics,
            component_sidecar_diagnostics,
        })
    }

    /// The site configuration.
    pub fn config(&self) -> &SiteConfig {
        &self.config
    }

    pub(crate) fn read_file(&self, path: &Path) -> Result<String, Diagnostic> {
        std::fs::read_to_string(path).map_err(|err| {
            Diagnostic::new(
                path.strip_prefix(&self.root).unwrap_or(path),
                1,
                1,
                format!("cannot read file: {err}"),
            )
        })
    }

    pub(crate) fn prop_error_diagnostic(&self, page_path: &Path, err: PropError) -> Diagnostic {
        Diagnostic::new(page_path, 1, 1, err.to_string())
    }

    pub(crate) fn strip_root(&self, path: &Path) -> PathBuf {
        path.strip_prefix(&self.root).unwrap_or(path).to_path_buf()
    }

    pub(crate) fn strip_root_diagnostic(&self, diagnostic: Diagnostic) -> Diagnostic {
        Diagnostic::new(
            self.strip_root(&diagnostic.path),
            diagnostic.line,
            diagnostic.column,
            diagnostic.message,
        )
    }

    pub(crate) fn append_markdown_component_diagnostics(&self, diagnostics: &mut Vec<Diagnostic>) {
        let mut seen: std::collections::BTreeSet<_> = diagnostics
            .iter()
            .map(|diagnostic| {
                (
                    diagnostic.path.clone(),
                    diagnostic.line,
                    diagnostic.column,
                    diagnostic.message.clone(),
                )
            })
            .collect();

        for diagnostic in &self.markdown_component_diagnostics {
            let key = (
                diagnostic.path.clone(),
                diagnostic.line,
                diagnostic.column,
                diagnostic.message.clone(),
            );

            if seen.insert(key) {
                diagnostics.push(diagnostic.clone());
            }
        }
    }
}
