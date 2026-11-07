//! Runtime view engine for rendering insular components and pages outside of
//! a full static-site build.
//!
//! `ViewEngine` is the entry point for Path 2: it loads `components/`,
//! `pages/`, and `layouts/` from a root directory and exposes methods to
//! render fragments or whole pages with a caller-supplied props bag. It is
//! framework-neutral: it returns `String` HTML or `Vec<mrk::Node>`, leaving
//! HTTP responses and asset serving to the caller.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::{Diagnostic, Props, Template, TemplateError, Value};

use crate::site::components::ComponentEntry;
use crate::site::config::{ConfigError, SiteConfig};
use crate::site::index::PageEntry;

/// Errors that can occur while loading or rendering through `ViewEngine`.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewEngineError {
    /// Configuration error.
    Config(ConfigError),

    /// Site indexing error.
    Index(crate::site::index::IndexError),

    /// Template parse or analysis error.
    Template(TemplateError),

    /// A requested component, page, or layout was not found.
    NotFound {
        /// What kind of resource was missing.
        kind: &'static str,

        /// The name or path that was requested.
        name: String,
    },

    /// One or more diagnostics from rendering.
    Diagnostics(Vec<Diagnostic>),
}

impl std::fmt::Display for ViewEngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViewEngineError::Config(err) => write!(f, "{err}"),
            ViewEngineError::Index(err) => write!(f, "{err}"),
            ViewEngineError::Template(err) => write!(f, "{err}"),
            ViewEngineError::NotFound { kind, name } => {
                write!(f, "{kind} `{name}` not found")
            }
            ViewEngineError::Diagnostics(diagnostics) => {
                for diagnostic in diagnostics {
                    writeln!(
                        f,
                        "{}:{}:{}: {}",
                        diagnostic.path.display(),
                        diagnostic.line,
                        diagnostic.column,
                        diagnostic.message
                    )?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ViewEngineError {}

impl From<ConfigError> for ViewEngineError {
    fn from(err: ConfigError) -> Self {
        ViewEngineError::Config(err)
    }
}

impl From<crate::site::index::IndexError> for ViewEngineError {
    fn from(err: crate::site::index::IndexError) -> Self {
        ViewEngineError::Index(err)
    }
}

impl From<TemplateError> for ViewEngineError {
    fn from(err: TemplateError) -> Self {
        ViewEngineError::Template(err)
    }
}

/// A loaded view engine ready to render components and pages.
#[derive(Debug, Clone)]
pub struct ViewEngine {
    root: PathBuf,
    config: SiteConfig,
    components: BTreeMap<String, ComponentEntry>,
    pages: BTreeMap<PathBuf, PageEntry>,
    layouts: BTreeMap<String, PathBuf>,
}

impl ViewEngine {
    /// Load a view engine from a root directory.
    ///
    /// Discovers `components/`, `pages/`, and `layouts/` if they exist. Reads
    /// `insular.json` for aliases, default layout, and other settings when
    /// present; missing config uses defaults.
    pub fn load(root: &Path) -> Result<Self, ViewEngineError> {
        let config = crate::site::config::load(root)?;
        let index = crate::site::index::index(root)?;
        let components: BTreeMap<String, ComponentEntry> =
            crate::site::components::discover(&root.join("components"))
                .into_iter()
                .map(|entry| (entry.name.clone(), entry))
                .collect();

        Ok(Self {
            root: root.to_path_buf(),
            config,
            components,
            pages: index.pages,
            layouts: index.layouts,
        })
    }

    /// Render a component by tag name to an HTML string.
    ///
    /// The component is discovered from `components/` and its imports are
    /// resolved relative to the component file or against configured aliases.
    pub fn render(&self, tag: &str, props: &Props) -> Result<String, ViewEngineError> {
        let nodes = self.render_nodes(tag, props)?;
        Ok(crate::render_nodes(&nodes))
    }

    /// Render a component by tag name to a list of `mrk::Node`.
    pub fn render_nodes(
        &self,
        tag: &str,
        props: &Props,
    ) -> Result<Vec<mrk::Node>, ViewEngineError> {
        let entry = self
            .components
            .get(tag)
            .ok_or_else(|| ViewEngineError::NotFound {
                kind: "component",
                name: tag.to_string(),
            })?;

        let template = Template::parse_file_with_aliases(&entry.html_path, &self.config.aliases)?;
        let ctx = insular_core::template::render::Context::default();
        Ok(template.nodes_with_context(props, &insular_core::Slots::default(), &ctx))
    }

    /// Render an arbitrary template file to an HTML string.
    ///
    /// Imports inside the file resolve relative to the file or against
    /// configured aliases.
    pub fn render_file(&self, path: &Path, props: &Props) -> Result<String, ViewEngineError> {
        let nodes = self.render_file_nodes(path, props)?;
        Ok(crate::render_nodes(&nodes))
    }

    /// Render an arbitrary template file to a list of `mrk::Node`.
    pub fn render_file_nodes(
        &self,
        path: &Path,
        props: &Props,
    ) -> Result<Vec<mrk::Node>, ViewEngineError> {
        let template = Template::parse_file_with_aliases(path, &self.config.aliases)?;
        let ctx = insular_core::template::render::Context::default();
        Ok(template.nodes_with_context(props, &insular_core::Slots::default(), &ctx))
    }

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
        let nodes = self.render_page_nodes(name, props, layout)?;
        Ok(crate::render_nodes(&nodes))
    }

    /// Render a page by logical name to a list of `mrk::Node`.
    pub fn render_page_nodes(
        &self,
        name: &str,
        props: &Props,
        layout: Option<Option<&str>>,
    ) -> Result<Vec<mrk::Node>, ViewEngineError> {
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

        if layout_name.is_none() && !page_analysis.named_slots.is_empty() {
            return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                &page_relative,
                1,
                1,
                "page has top-level `<template slot=\"...\">` but no layout is selected",
            )]));
        }

        let ctx = insular_core::template::render::Context::default();

        if let Some(name) = layout_name {
            if crate::site::build::is_full_document(&page_analysis.template) {
                return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    &page_relative,
                    1,
                    1,
                    "full-document pages cannot use a layout",
                )]));
            }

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
            Ok(layout.nodes_with_context(&page_props, &slots, &ctx))
        } else {
            Ok(page_analysis.template.nodes_with_context(
                &page_props,
                &insular_core::Slots::default(),
                &ctx,
            ))
        }
    }

    fn page_props(&self, page_path: &Path, caller_props: &Props) -> Result<Props, ViewEngineError> {
        for name in &["site", "page", "collections"] {
            if caller_props.contains_key(*name) {
                return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    page_path,
                    1,
                    1,
                    format!("reserved prop name `{name}` cannot be supplied by caller"),
                )]));
            }
        }

        let url = crate::site::build::url_for_page(page_path, self.config.url_style);
        let mut page_map = BTreeMap::new();
        page_map.insert(
            "path".to_string(),
            Value::from(crate::site::build::posix_path(page_path)),
        );
        page_map.insert("url".to_string(), Value::from(url));
        let page = Value::Map(page_map);

        let mut props = BTreeMap::new();
        props.insert("site".to_string(), self.config.site.clone());
        for (key, value) in caller_props {
            props.insert(key.clone(), value.clone());
        }
        props.insert("page".to_string(), page);
        Ok(props)
    }

    /// The site configuration used by this engine.
    pub fn config(&self) -> &SiteConfig {
        &self.config
    }

    /// The component registry keyed by tag name.
    pub fn components(&self) -> &BTreeMap<String, ComponentEntry> {
        &self.components
    }

    /// The page index keyed by root-relative path.
    pub fn pages(&self) -> &BTreeMap<PathBuf, PageEntry> {
        &self.pages
    }

    /// The layout index keyed by layout name.
    pub fn layouts(&self) -> &BTreeMap<String, PathBuf> {
        &self.layouts
    }

    /// The view engine root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_root() -> PathBuf {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-view-engine-{n}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write<P: AsRef<Path>>(path: P, content: &str) {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    fn props(value: &str) -> Props {
        match insular_core::json::decode(value).unwrap() {
            insular_core::Value::Map(map) => map,
            _ => panic!("props must be an object"),
        }
    }

    #[test]
    fn loads_components_and_renders_by_tag() {
        let root = temp_root();
        write(
            root.join("components/card.html"),
            "<div class=\"card\">{{ title }}</div>",
        );

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render("card", &props(r#"{"title":"Hello"}"#))
            .unwrap();

        assert_eq!(html, r#"<div class="card">Hello</div>"#);
    }

    #[test]
    fn render_errors_on_unknown_component() {
        let root = temp_root();
        fs::create_dir_all(root.join("components")).unwrap();

        let engine = ViewEngine::load(&root).unwrap();
        let err = engine.render("missing", &BTreeMap::new()).unwrap_err();

        assert_eq!(
            err,
            ViewEngineError::NotFound {
                kind: "component",
                name: "missing".to_string(),
            }
        );
    }

    #[test]
    fn render_file_resolves_imports_relative_to_file() {
        let root = temp_root();
        write(
            root.join("components/card.html"),
            "<span>{{ label }}</span>",
        );
        write(
            root.join("views/panel.html"),
            r#"<link rel="insular-import" href="../components/card.html"><card label="Hi"></card>"#,
        );

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_file(&root.join("views/panel.html"), &BTreeMap::new())
            .unwrap();

        assert_eq!(html, "<span>Hi</span>");
    }

    #[test]
    fn render_uses_global_aliases_from_config() {
        let root = temp_root();
        write(
            root.join("components/button.html"),
            "<button>{{ label }}</button>",
        );
        write(
            root.join("insular.json"),
            r#"{"aliases":{"btn":"./components/button.html"}}"#,
        );
        write(
            root.join("components/wrapper.html"),
            r#"<link rel="insular-import" href="btn"><btn label="Go"></btn>"#,
        );

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine.render("wrapper", &BTreeMap::new()).unwrap();

        assert_eq!(html, "<button>Go</button>");
    }

    #[test]
    fn component_assets_returns_sibling_paths() {
        let root = temp_root();
        write(root.join("components/card.html"), "<div></div>");
        write(root.join("components/card.css"), ".card{}");
        write(root.join("components/card.js"), "export {};");

        let engine = ViewEngine::load(&root).unwrap();
        let assets = engine.component_assets("card").unwrap();

        assert_eq!(assets.css, Some(root.join("components/card.css")));
        assert_eq!(assets.js, Some(root.join("components/card.js")));

        let link = assets.link_tag(|p| {
            format!(
                "/assets/{}",
                p.strip_prefix(&root).unwrap().to_string_lossy()
            )
        });
        assert_eq!(
            link,
            Some(r#"<link rel="stylesheet" href="/assets/components/card.css">"#.to_string())
        );
    }

    #[test]
    fn render_page_without_layout() {
        let root = temp_root();
        write(
            root.join("pages/about.html"),
            "<h1>{{ title }}</h1><p>{{ page.url }}</p>",
        );

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_page("about", &props(r#"{"title":"About"}"#), None)
            .unwrap();

        assert_eq!(html, "<h1>About</h1><p>/about/</p>");
    }

    #[test]
    fn render_page_with_layout() {
        let root = temp_root();
        write(root.join("layouts/base.html"), "<main><slot></slot></main>");
        write(root.join("pages/about.html"), "<h1>{{ title }}</h1>");
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_page("about", &props(r#"{"title":"About"}"#), None)
            .unwrap();

        assert_eq!(html, "<main><h1>About</h1></main>");
    }

    #[test]
    fn render_page_layout_override() {
        let root = temp_root();
        write(root.join("layouts/base.html"), "<main><slot></slot></main>");
        write(
            root.join("layouts/other.html"),
            "<article><slot></slot></article>",
        );
        write(root.join("pages/about.html"), "<h1>{{ title }}</h1>");
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_page("about", &props(r#"{"title":"About"}"#), Some(Some("other")))
            .unwrap();

        assert_eq!(html, "<article><h1>About</h1></article>");
    }

    #[test]
    fn render_page_layout_opt_out() {
        let root = temp_root();
        write(root.join("layouts/base.html"), "<main><slot></slot></main>");
        write(root.join("pages/about.html"), "<h1>{{ title }}</h1>");
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_page("about", &props(r#"{"title":"About"}"#), Some(None))
            .unwrap();

        assert_eq!(html, "<h1>About</h1>");
    }

    #[test]
    fn render_page_named_slots_fill_layout() {
        let root = temp_root();
        write(
            root.join("layouts/base.html"),
            "<header><slot name=\"header\"></slot></header><main><slot></slot></main>",
        );
        write(
            root.join("pages/about.html"),
            r#"<template slot="header"><span>Header</span></template><h1>{{ title }}</h1>"#,
        );
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_page("about", &props(r#"{"title":"About"}"#), None)
            .unwrap();

        assert_eq!(
            html,
            "<header><span>Header</span></header><main><h1>About</h1></main>"
        );
    }

    #[test]
    fn render_page_rejects_full_document_with_layout() {
        let root = temp_root();
        write(root.join("layouts/base.html"), "<main><slot></slot></main>");
        write(
            root.join("pages/about.html"),
            "<!DOCTYPE html><html><body><h1>Hi</h1></body></html>",
        );
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let err = engine
            .render_page("about", &BTreeMap::new(), None)
            .unwrap_err();

        assert!(matches!(err, ViewEngineError::Diagnostics(_)));
    }
}
