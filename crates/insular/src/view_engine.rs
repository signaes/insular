//! Runtime view engine for rendering insular components and pages outside of
//! a full static-site build.
//!
//! `ViewEngine` is the entry point for Path 2: it loads `components/`,
//! `pages/`, and `layouts/` from a root directory and exposes methods to
//! render fragments or whole pages with a caller-supplied props bag. It is
//! framework-neutral: it returns `String` HTML or `Vec<mrk::Node>`, leaving
//! HTTP responses and asset serving to the caller.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use insular_core::{Diagnostic, Props, Template, TemplateError, Value};

pub use crate::site::salt_assets::SaltUsage;

use crate::site::components::ComponentEntry;
use crate::site::config::{ConfigError, SiteConfig};
use crate::site::index::{ContentEntry, PageEntry};
use crate::site::js_view_codegen::{JsCodegenError, generate_view};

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

    /// JavaScript view generation failed for an island component.
    JsCodegen(JsCodegenError),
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
            ViewEngineError::JsCodegen(err) => write!(f, "{err}"),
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

impl From<JsCodegenError> for ViewEngineError {
    fn from(err: JsCodegenError) -> Self {
        ViewEngineError::JsCodegen(err)
    }
}

/// Client-side asset requirements discovered from a rendered fragment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderMetadata {
    /// Island names stamped in the rendered output.
    pub islands: BTreeSet<String>,

    /// Salt feature usage found in the rendered output.
    pub salt: SaltUsage,
}

impl RenderMetadata {
    /// Merge another metadata bag into this one.
    pub fn merge(&mut self, other: &RenderMetadata) {
        self.islands.extend(other.islands.iter().cloned());
        self.salt.actions.extend(other.salt.actions.iter().cloned());
        self.salt
            .modifiers
            .extend(other.salt.modifiers.iter().cloned());
        self.salt.scopes.extend(other.salt.scopes.iter().cloned());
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
    data: BTreeMap<String, String>,
    collections: BTreeMap<String, Vec<Value>>,
    content: BTreeMap<PathBuf, ContentEntry>,
}

impl ViewEngine {
    /// Load a view engine from a root directory.
    ///
    /// Discovers `components/`, `pages/`, `layouts/`, `collections/`, and
    /// `content/` if they exist. Reads `insular.json` for aliases, default
    /// layout, and other settings when present; missing config uses defaults.
    pub fn load(root: &Path) -> Result<Self, ViewEngineError> {
        let config = crate::site::config::load(root)?;
        let index = crate::site::index::index(root)?;
        let components: BTreeMap<String, ComponentEntry> =
            crate::site::components::discover(&root.join("components"))
                .into_iter()
                .map(|entry| (entry.name.clone(), entry))
                .collect();
        let collections = parse_collections(root, &index, config.url_style, &config.site)?;

        Ok(Self {
            root: root.to_path_buf(),
            config,
            components,
            pages: index.pages,
            layouts: index.layouts,
            data: index.data,
            collections,
            content: index.content,
        })
    }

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
        let ctx = insular_core::template::render::Context::default();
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
        let ctx = insular_core::template::render::Context::default();
        let nodes = template.nodes_with_context(props, &insular_core::Slots::default(), &ctx);
        let meta = metadata_from_nodes(&nodes);
        Ok((nodes, meta))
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

        if layout_name.is_none() && !page_analysis.named_slots.is_empty() {
            return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                &page_relative,
                1,
                1,
                "page has top-level `<template slot=\"...\">` but no layout is selected",
            )]));
        }

        let ctx = insular_core::template::render::Context::default();

        let nodes = if let Some(name) = layout_name {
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

        let parsed = crate::site::markdown::parse(&source, &content_relative).map_err(|err| {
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

        let body_nodes = mrk_html::parse_fragment(&parsed.body_html)
            .map_err(|err| {
                ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    &content_relative,
                    1,
                    1,
                    format!("markdown HTML error: {err}"),
                )])
            })?
            .iter()
            .map(mrk_html::to_mrk)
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

    fn content_props(
        &self,
        content_path: &Path,
        parsed: &crate::site::markdown::ParsedMarkdown,
        caller_props: &Props,
    ) -> Result<(Props, Option<Option<String>>), ViewEngineError> {
        for name in &["site", "page", "collections"] {
            if caller_props.contains_key(*name) {
                return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    content_path,
                    1,
                    1,
                    format!("reserved prop name `{name}` cannot be supplied by caller"),
                )]));
            }
        }

        let url = crate::site::build::url_for_page(content_path, self.config.url_style);
        let mut page_map = BTreeMap::new();
        page_map.insert(
            "path".to_string(),
            Value::from(crate::site::build::posix_path(content_path)),
        );
        page_map.insert("url".to_string(), Value::from(url));
        page_map.insert("content".to_string(), Value::from(parsed.body_html.clone()));
        page_map.insert(
            "markdown".to_string(),
            Value::from(parsed.body_markdown.clone()),
        );
        let page = Value::Map(page_map);

        let mut merged_frontmatter = parsed.frontmatter.clone();
        let sidecar_source = self
            .content
            .get(content_path)
            .and_then(|e| e.sidecar.as_deref());
        if let Some(source) = sidecar_source {
            let sidecar = insular_core::json::decode(source).map_err(|err| {
                ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    content_path,
                    1,
                    1,
                    format!("content sidecar JSON error: {err}"),
                )])
            })?;
            let Value::Map(map) = sidecar else {
                return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    content_path,
                    1,
                    1,
                    "content sidecar must be a JSON object",
                )]));
            };
            for (key, value) in map {
                merged_frontmatter.insert(key, value);
            }
        }

        let layout = merged_frontmatter
            .remove("layout")
            .map(|value| match value {
                Value::Null => None,
                Value::Str(name) => Some(name.into_owned()),
                _ => None,
            });

        let sidecar_source = if merged_frontmatter.is_empty() {
            None
        } else {
            Some(insular_core::json::encode(&Value::Map(merged_frontmatter)))
        };

        let mut props = crate::site::props::merge(
            &self.config.site,
            &self.data,
            &self.collections,
            sidecar_source.as_deref(),
            page.clone(),
            content_path,
        )
        .map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(content_path, 1, 1, err.to_string())])
        })?;

        for (key, value) in caller_props {
            props.insert(key.clone(), value.clone());
        }

        props.insert("page".to_string(), page);
        Ok((props, layout))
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

        let sidecar_source = self.pages.get(page_path).and_then(|e| e.sidecar.as_deref());

        let mut props = crate::site::props::merge(
            &self.config.site,
            &self.data,
            &self.collections,
            sidecar_source,
            page.clone(),
            page_path,
        )
        .map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(page_path, 1, 1, err.to_string())])
        })?;

        for (key, value) in caller_props {
            props.insert(key.clone(), value.clone());
        }

        // Re-insert page so injected metadata wins over caller props.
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

    /// The data files exposed as props on every page and content render.
    pub fn data(&self) -> &BTreeMap<String, String> {
        &self.data
    }

    /// The parsed collections available to every page and content render.
    pub fn collections(&self) -> &BTreeMap<String, Vec<Value>> {
        &self.collections
    }

    /// The indexed markdown content pages.
    pub fn content(&self) -> &BTreeMap<PathBuf, ContentEntry> {
        &self.content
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
        Ok(generate_view(template.analyzed())?)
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

        let (css, js) = crate::site::island_assets::island_sibling_assets(&entry.html_path);
        let js_path = js.map(|sibling| sibling.path().to_path_buf());

        Ok(ComponentAssets { css, js: js_path })
    }

    /// Generate a tree-shaken salt bundle for the requested usage.
    pub fn salt_bundle(&self, usage: &SaltUsage) -> String {
        crate::site::salt_assets::generate_bundle(usage)
    }
}

fn metadata_from_nodes(nodes: &[mrk::Node]) -> RenderMetadata {
    RenderMetadata {
        islands: crate::site::island_assets::collect_island_names_from_nodes(nodes),
        salt: crate::site::salt_assets::collect_usage_from_nodes(nodes),
    }
}

fn parse_collections(
    _root: &Path,
    index: &crate::site::index::SiteIndex,
    url_style: crate::site::config::UrlStyle,
    _site: &Value,
) -> Result<BTreeMap<String, Vec<Value>>, ViewEngineError> {
    let mut collections: BTreeMap<String, Vec<Value>> = BTreeMap::new();

    for (name, records) in &index.collections {
        let mut parsed = Vec::with_capacity(records.len());
        for (path, source) in records {
            let value = insular_core::json::decode(source).map_err(|err| {
                ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    path,
                    1,
                    1,
                    format!("collection record JSON error: {err}"),
                )])
            })?;

            if !matches!(value, Value::Map(_)) {
                return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    path,
                    1,
                    1,
                    "collection record must be a JSON object",
                )]));
            }

            parsed.push(value);
        }
        collections.insert(name.clone(), parsed);
    }

    for (relative, entry) in &index.content {
        let Some(collection_name) = relative
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
        else {
            continue;
        };

        let md_source = std::fs::read_to_string(&entry.md_path).map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(
                relative,
                1,
                1,
                format!("cannot read markdown content page: {err}"),
            )])
        })?;

        let parsed = crate::site::markdown::parse(&md_source, relative).map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(
                relative,
                err.line,
                err.column,
                err.message,
            )])
        })?;

        let mut record = parsed.frontmatter;
        record.insert(
            "url".to_string(),
            Value::from(crate::site::build::url_for_page(relative, url_style)),
        );
        record.insert(
            "path".to_string(),
            Value::from(crate::site::build::posix_path(relative)),
        );
        record.insert("content".to_string(), Value::from(parsed.body_html));

        collections
            .entry(collection_name.to_string())
            .or_default()
            .push(Value::Map(record));
    }

    for records in collections.values_mut() {
        records.sort_by(|a, b| match (a, b) {
            (Value::Map(a_map), Value::Map(b_map)) => {
                let a_path = a_map.get("path").and_then(|v| v.as_str()).unwrap_or("");
                let b_path = b_map.get("path").and_then(|v| v.as_str()).unwrap_or("");
                a_path.cmp(b_path)
            }
            _ => std::cmp::Ordering::Equal,
        });
    }

    Ok(collections)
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

        assert_eq!(html, "<span data-insular-component=\"card\">Hi</span>");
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

        assert_eq!(html, "<button data-insular-component=\"btn\">Go</button>");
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

    #[test]
    fn data_available_in_render_page() {
        let root = temp_root();
        write(root.join("pages/index.html"), "<p>{{ nav.from }}</p>");
        write(root.join("data/nav.json"), r#"{"from":"data"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine.render_page("index", &BTreeMap::new(), None).unwrap();

        assert_eq!(html, "<p>data</p>");
    }

    #[test]
    fn collections_available_in_render_page() {
        let root = temp_root();
        write(
            root.join("pages/index.html"),
            "<p>{{ collections.blog[0].title }}</p>",
        );
        write(root.join("collections/blog/a.json"), r#"{"title":"A"}"#);
        write(root.join("collections/blog/b.json"), r#"{"title":"B"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine.render_page("index", &BTreeMap::new(), None).unwrap();

        assert_eq!(html, "<p>A</p>");
    }

    #[test]
    fn content_directory_becomes_collection() {
        let root = temp_root();
        write(
            root.join("pages/index.html"),
            "<p>{{ collections.blog[0].title }}</p>",
        );
        write(
            root.join("content/blog/hello.md"),
            "---\ntitle: Hello\n---\n\nBody.\n",
        );

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine.render_page("index", &BTreeMap::new(), None).unwrap();

        assert_eq!(html, "<p>Hello</p>");
    }

    #[test]
    fn render_content_renders_markdown_through_layout() {
        let root = temp_root();
        write(root.join("layouts/base.html"), "<main><slot></slot></main>");
        write(
            root.join("content/about.md"),
            "---\ntitle: About\n---\n\n# About\n\nHello.\n",
        );
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_content("about", &BTreeMap::new(), None)
            .unwrap();

        assert_eq!(html, "<main><h1>About</h1>\n<p>Hello.</p>\n</main>");
    }

    #[test]
    fn render_content_injects_page_props() {
        let root = temp_root();
        write(
            root.join("layouts/base.html"),
            "<h1>{{ title }}</h1><div :html=\"page.content\"></div><pre :html=\"page.markdown\"></pre>",
        );
        write(
            root.join("content/hello.md"),
            "---\ntitle: Hello\n---\n\nBody.\n",
        );
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_content("hello", &BTreeMap::new(), None)
            .unwrap();

        assert!(html.contains("<h1>Hello</h1>"));
        assert!(html.contains("<div><p>Body.</p>\n</div>"));
        assert!(html.contains("<pre>"));
        assert!(html.contains("Body."));
        assert!(html.contains("</pre>"));
    }

    #[test]
    fn render_content_uses_sidecar_props() {
        let root = temp_root();
        write(
            root.join("layouts/base.html"),
            "<span>{{ author }}</span><main><slot></slot></main>",
        );
        write(root.join("content/post.md"), "# Post\n");
        write(root.join("content/post.json"), r#"{"author":"Ada"}"#);
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_content("post", &BTreeMap::new(), None)
            .unwrap();

        assert!(html.contains("<span>Ada</span>"));
        assert!(html.contains("<main><h1>Post</h1>\n</main>"));
    }

    #[test]
    fn render_content_layout_override() {
        let root = temp_root();
        write(root.join("layouts/base.html"), "<main><slot></slot></main>");
        write(
            root.join("layouts/other.html"),
            "<article><slot></slot></article>",
        );
        write(root.join("content/about.md"), "# About\n");
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_content("about", &BTreeMap::new(), Some(Some("other")))
            .unwrap();

        assert_eq!(html, "<article><h1>About</h1>\n</article>");
    }

    #[test]
    fn render_content_layout_opt_out() {
        let root = temp_root();
        write(root.join("layouts/base.html"), "<main><slot></slot></main>");
        write(root.join("content/about.md"), "# About\n");
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_content("about", &BTreeMap::new(), Some(None))
            .unwrap();

        assert_eq!(html, "<h1>About</h1>\n");
    }

    #[test]
    fn render_content_errors_on_missing_content() {
        let root = temp_root();
        fs::create_dir_all(root.join("content")).unwrap();

        let engine = ViewEngine::load(&root).unwrap();
        let err = engine
            .render_content("missing", &BTreeMap::new(), None)
            .unwrap_err();

        assert_eq!(
            err,
            ViewEngineError::NotFound {
                kind: "content",
                name: "missing".to_string(),
            }
        );
    }

    #[test]
    fn render_content_layout_from_frontmatter() {
        let root = temp_root();
        write(root.join("layouts/base.html"), "<main><slot></slot></main>");
        write(
            root.join("layouts/other.html"),
            "<article><slot></slot></article>",
        );
        write(
            root.join("content/about.md"),
            "---\nlayout: other\n---\n\n# About\n",
        );
        write(root.join("insular.json"), r#"{"layout":"base"}"#);

        let engine = ViewEngine::load(&root).unwrap();
        let html = engine
            .render_content("about", &BTreeMap::new(), None)
            .unwrap();

        assert_eq!(html, "<article><h1>About</h1>\n</article>");
    }

    #[test]
    fn render_with_metadata_reports_island() {
        let root = temp_root();
        write(
            root.join("components/counter.html"),
            "<span>{{ count }}</span>",
        );
        write(
            root.join("components/counter.js"),
            "export function init() {}",
        );
        write(
            root.join("pages/index.html"),
            r#"<link rel="insular-import" href="../components/counter.html"><counter :island="counter" count="{{ 0 }}"></counter>"#,
        );

        let engine = ViewEngine::load(&root).unwrap();
        let (html, meta) = engine
            .render_page_with_metadata("index", &BTreeMap::new(), None)
            .unwrap();

        assert!(html.contains("data-insular-island=\"counter\""));
        assert!(meta.islands.contains("counter"));
        assert!(meta.salt.is_empty());
    }

    #[test]
    fn render_with_metadata_reports_salt() {
        let root = temp_root();
        write(
            root.join("pages/index.html"),
            r#"<button @click="toggle('.menu', 'open')">Toggle</button><div class="menu"></div>"#,
        );

        let engine = ViewEngine::load(&root).unwrap();
        let (html, meta) = engine
            .render_page_with_metadata("index", &BTreeMap::new(), None)
            .unwrap();

        assert!(html.contains("data-insular-salt-click"));
        assert!(meta.salt.actions.contains("toggle"));
        assert!(meta.islands.is_empty());
    }

    #[test]
    fn render_nodes_with_metadata_returns_nodes_and_metadata() {
        let root = temp_root();
        write(
            root.join("pages/index.html"),
            r#"<button @click="show('.menu')">Show</button>"#,
        );

        let engine = ViewEngine::load(&root).unwrap();
        let (nodes, meta) = engine
            .render_page_nodes_with_metadata("index", &BTreeMap::new(), None)
            .unwrap();

        assert!(!nodes.is_empty());
        assert!(meta.salt.actions.contains("show"));
    }

    #[test]
    fn island_view_js_generates_view_module() {
        let root = temp_root();
        write(
            root.join("components/counter.html"),
            "<span>{{ count }}</span>",
        );
        write(
            root.join("components/counter.js"),
            "export function init() {}",
        );
        write(
            root.join("pages/index.html"),
            r#"<link rel="insular-import" href="../components/counter.html"><counter :island="counter" count="{{ 0 }}"></counter>"#,
        );

        let engine = ViewEngine::load(&root).unwrap();
        engine
            .render_page_with_metadata("index", &BTreeMap::new(), None)
            .unwrap();
        let js = engine.island_view_js("counter").unwrap();

        assert!(js.contains("export default function view"));
    }

    #[test]
    fn island_assets_returns_sibling_paths_for_island() {
        let root = temp_root();
        write(root.join("components/counter.html"), "<span></span>");
        write(root.join("components/counter.css"), ".counter{}");
        write(root.join("components/counter.js"), "export {}");

        let engine = ViewEngine::load(&root).unwrap();
        let assets = engine.island_assets("counter").unwrap();

        assert_eq!(assets.css, Some(root.join("components/counter.css")));
        assert_eq!(assets.js, Some(root.join("components/counter.js")));
    }

    #[test]
    fn salt_bundle_includes_used_action() {
        let root = temp_root();
        write(
            root.join("pages/index.html"),
            r#"<button @click="toggle('.menu', 'open')">Toggle</button>"#,
        );

        let engine = ViewEngine::load(&root).unwrap();
        let (_, meta) = engine
            .render_page_with_metadata("index", &BTreeMap::new(), None)
            .unwrap();
        let bundle = engine.salt_bundle(&meta.salt);

        assert!(bundle.contains("function toggle"));
    }
}
