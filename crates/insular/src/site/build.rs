//! Site building, checking, and loading.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::template::ast::ComponentDef;
use insular_core::{Diagnostic, Slots, Template, TemplateError, Value};

use crate::site::component_assets;
use crate::site::config::{PropCheck, SiteConfig, UrlStyle};
use crate::site::index::{PageEntry, SiteIndex};
use crate::site::island_assets;
use crate::site::props::{self as prop_ops, PropError};
use crate::site::salt_assets::{self, SaltUsage};

/// Errors that can occur while loading, checking, or building a site.
#[derive(Debug, Clone, PartialEq)]
pub enum SiteError {
    /// Configuration error.
    Config(crate::site::config::ConfigError),

    /// Site indexing error.
    Index(crate::site::index::IndexError),

    /// Page prop preparation error.
    Props(PropError),

    /// Template parse or analysis error.
    Template(TemplateError),

    /// One or more diagnostics from site-level checks.
    Diagnostics(Vec<Diagnostic>),

    /// I/O error.
    Io(String),
}

impl std::fmt::Display for SiteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SiteError::Config(err) => write!(f, "{err}"),
            SiteError::Index(err) => write!(f, "{err}"),
            SiteError::Props(err) => write!(f, "{err}"),
            SiteError::Template(err) => write!(f, "{err}"),
            SiteError::Diagnostics(diagnostics) => {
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
            SiteError::Io(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

impl std::error::Error for SiteError {}

impl From<crate::site::config::ConfigError> for SiteError {
    fn from(err: crate::site::config::ConfigError) -> Self {
        SiteError::Config(err)
    }
}

impl From<crate::site::index::IndexError> for SiteError {
    fn from(err: crate::site::index::IndexError) -> Self {
        SiteError::Index(err)
    }
}

impl From<PropError> for SiteError {
    fn from(err: PropError) -> Self {
        SiteError::Props(err)
    }
}

impl From<TemplateError> for SiteError {
    fn from(err: TemplateError) -> Self {
        SiteError::Template(err)
    }
}

/// A loaded site ready to check or build.
pub struct Site {
    root: PathBuf,
    config: SiteConfig,
    index: SiteIndex,
    collections: BTreeMap<String, Vec<Value>>,
}

pub(crate) use crate::site::pipeline::render::{RenderSource, RenderTask};

/// A single route parsed from a dynamic route sidecar.
struct DynamicRoute {
    /// Parameter values for this route, e.g. `{ "slug": "hello" }`.
    params: BTreeMap<String, String>,

    /// Extra props declared for this route.
    props: BTreeMap<String, Value>,
}

impl Site {
    /// The site root directory.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Load a site from a root directory.
    pub fn load(root: &Path) -> Result<Self, SiteError> {
        let config = crate::site::config::load(root)?;
        let index = crate::site::index::index(root)?;
        let collections = parse_collections(root, &index, config.url_style, &config.site)?;

        Ok(Self {
            root: root.to_path_buf(),
            config,
            index,
            collections,
        })
    }

    /// The site configuration.
    pub fn config(&self) -> &SiteConfig {
        &self.config
    }

    /// Check the site and return any diagnostics.
    pub fn check(&self) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();

        let tasks = match self.collect_render_tasks() {
            Ok(tasks) => tasks,
            Err(err) => {
                diagnostics.push(err);
                return diagnostics;
            }
        };

        for task in &tasks {
            self.check_page(task, &mut diagnostics);
        }

        let components_root = self.root.join("components");
        let manifest = match crate::site::assets::AssetManifest::build(
            &self.root,
            &components_root,
            &self.index.static_files,
        ) {
            Ok(manifest) => manifest,
            Err(err) => {
                diagnostics.push(Diagnostic::new(
                    &self.root,
                    1,
                    1,
                    format!("cannot build asset manifest: {err}"),
                ));
                return diagnostics;
            }
        };

        self.check_asset_references(&tasks, &manifest, &mut diagnostics);
        self.check_css_files(&manifest, &mut diagnostics);

        diagnostics
    }

    fn check_asset_references(
        &self,
        tasks: &[RenderTask],
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for task in tasks {
            match task.source {
                crate::site::pipeline::render::RenderSource::Html => {
                    self.check_html_asset_references(task, manifest, diagnostics);
                }
                crate::site::pipeline::render::RenderSource::Markdown => {
                    self.check_markdown_asset_references(task, manifest, diagnostics);
                }
            }
        }
    }

    fn check_css_files(
        &self,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if !self.config.css.validate {
            return;
        }

        for relative in crate::site::css::files_to_validate(&self.config.theme, manifest) {
            let path = self.root.join(&relative);
            match self.read_file(&path) {
                Ok(source) => {
                    if let Some(diagnostic) = crate::site::css::validate_file(&relative, &source) {
                        diagnostics.push(diagnostic);
                    }
                }
                Err(err) => {
                    diagnostics.push(err);
                }
            }
        }
    }

    fn check_html_asset_references(
        &self,
        task: &RenderTask,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let page_path = self.root.join(&task.template_path);
        let Ok(source) = self.read_file(&page_path) else {
            return;
        };
        let page_analysis =
            match Template::parse_page_with_aliases(&source, &page_path, &self.config.aliases) {
                Ok(analysis) => analysis,
                Err(_) => return,
            };
        self.check_template_assets(
            &page_analysis.template,
            &task.template_path,
            manifest,
            diagnostics,
        );

        if let Some(name) = self.config.layout.as_ref() {
            let layout_path = self.root.join("layouts").join(format!("{name}.html"));
            let layout_relative = self.strip_root(&layout_path);
            if let Ok(layout) =
                Template::parse_file_with_aliases(&layout_path, &self.config.aliases)
            {
                self.check_template_assets(&layout, &layout_relative, manifest, diagnostics);
            }
        }
    }

    fn check_markdown_asset_references(
        &self,
        task: &RenderTask,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let md_path = self.root.join(&task.template_path);
        let Ok(source) = self.read_file(&md_path) else {
            return;
        };
        let parsed = match crate::site::markdown::parse(&source, &md_path) {
            Ok(parsed) => parsed,
            Err(_) => return,
        };

        let sidecar_value = match self
            .parse_sidecar_layout_from_source(&task.logical_path, task.sidecar.as_deref())
        {
            Ok(value) => value,
            Err(_) => return,
        };

        let props = match self.markdown_props(&task.logical_path, &parsed, &sidecar_value) {
            Ok(props) => props,
            Err(_) => return,
        };

        let asset_functions =
            crate::site::assets::AssetFunctions::new(manifest.clone(), self.config.url_style);
        crate::site::markdown::rewrite_urls(&parsed.body_markdown, |url| {
            asset_functions.rewrite_markdown_url(url, &props)
        });

        for missing in asset_functions.take_missing() {
            diagnostics.push(Diagnostic::new(
                &task.template_path,
                1,
                1,
                format!("missing static asset `{missing}`"),
            ));
        }
    }

    fn check_template_assets(
        &self,
        template: &Template,
        path: &Path,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        use insular_core::template::ast::{AttrChunk, Directive, Node, TextChunk};

        let mut queue: Vec<&Node> = template.analyzed().roots.iter().collect();
        while let Some(node) = queue.pop() {
            match node {
                Node::Element(el) => {
                    for directive in &el.directives {
                        if let Directive::Each { expr, .. }
                        | Directive::If(expr)
                        | Directive::ElseIf(expr)
                        | Directive::Html(expr) = directive
                        {
                            Self::check_expr_assets(expr, path, manifest, diagnostics);
                        }
                    }
                    for attr in &el.attributes {
                        for chunk in &attr.value {
                            if let AttrChunk::Expr(expr) = chunk {
                                Self::check_expr_assets(expr, path, manifest, diagnostics);
                            }
                        }
                    }
                    queue.extend(el.children.iter());
                }
                Node::Component(cc) => {
                    for attr in &cc.forwarded {
                        for chunk in &attr.value {
                            if let AttrChunk::Expr(expr) = chunk {
                                Self::check_expr_assets(expr, path, manifest, diagnostics);
                            }
                        }
                    }
                    for chunks in cc.props.values() {
                        for chunk in chunks {
                            if let AttrChunk::Expr(expr) = chunk {
                                Self::check_expr_assets(expr, path, manifest, diagnostics);
                            }
                        }
                    }
                    for directive in &cc.directives {
                        if let Directive::Each { expr, .. }
                        | Directive::If(expr)
                        | Directive::ElseIf(expr)
                        | Directive::Html(expr) = directive
                        {
                            Self::check_expr_assets(expr, path, manifest, diagnostics);
                        }
                    }
                    queue.extend(cc.default_slot.iter());
                    for children in cc.named_slots.values() {
                        queue.extend(children.iter());
                    }
                }
                Node::Text(chunks) => {
                    for chunk in chunks {
                        if let TextChunk::Expr(expr) = chunk {
                            Self::check_expr_assets(expr, path, manifest, diagnostics);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn check_expr_assets(
        expr: &insular_core::expr::Expr,
        path: &Path,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        use insular_core::Value;
        use insular_core::expr::Expr;

        match expr {
            Expr::Call { name, args } => {
                if (name.as_str() == "static" || name.as_str() == "components") && args.len() == 1 {
                    if let Expr::Literal(Value::Str(arg)) = &args[0] {
                        let exists = match name.as_str() {
                            "static" => manifest.static_url(arg).is_some(),
                            "components" => manifest.component_url(arg).is_some(),
                            _ => true,
                        };
                        if !exists {
                            diagnostics.push(Diagnostic::new(
                                path,
                                1,
                                1,
                                format!("missing asset `{name}('{arg}')`"),
                            ));
                        }
                    }
                }
                for arg in args {
                    Self::check_expr_assets(arg, path, manifest, diagnostics);
                }
            }
            Expr::Not(inner) => Self::check_expr_assets(inner, path, manifest, diagnostics),
            Expr::Or(left, right)
            | Expr::And(left, right)
            | Expr::Eq(left, right)
            | Expr::Ne(left, right)
            | Expr::Lt(left, right)
            | Expr::Le(left, right)
            | Expr::Gt(left, right)
            | Expr::Ge(left, right)
            | Expr::Coalesce(left, right) => {
                Self::check_expr_assets(left, path, manifest, diagnostics);
                Self::check_expr_assets(right, path, manifest, diagnostics);
            }
            _ => {}
        }
    }

    fn check_page(&self, task: &RenderTask, diagnostics: &mut Vec<Diagnostic>) {
        match task.source {
            crate::site::pipeline::render::RenderSource::Html => {
                self.check_html_page(task, diagnostics)
            }
            crate::site::pipeline::render::RenderSource::Markdown => {
                self.check_markdown_page(task, diagnostics)
            }
        }
    }

    fn check_html_page(&self, task: &RenderTask, diagnostics: &mut Vec<Diagnostic>) {
        let entry = PageEntry {
            html_path: self.root.join(&task.template_path),
            sidecar: task.sidecar.clone(),
        };

        let sidecar_value = match self.parse_sidecar_layout(&task.logical_path, &entry) {
            Ok(value) => value,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };

        let props = match self.page_props(&task.logical_path, &entry, &sidecar_value) {
            Ok(props) => props,
            Err(err) => {
                diagnostics.push(self.prop_error_diagnostic(&task.logical_path, err));
                return;
            }
        };

        let page_source = match self.read_file(&self.root.join(&task.template_path)) {
            Ok(source) => source,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };

        let page_origin = self.root.join(&task.template_path);
        let page_analysis = match Template::parse_page_with_aliases(
            &page_source,
            &page_origin,
            &self.config.aliases,
        ) {
            Ok(analysis) => analysis,
            Err(err) => {
                diagnostics.extend(
                    err.diagnostics
                        .into_iter()
                        .map(|d| self.strip_root_diagnostic(d)),
                );
                return;
            }
        };

        if self.config.prop_check == PropCheck::Strict {
            diagnostics.extend(prop_ops::check(
                &page_analysis.template,
                &props,
                &task.logical_path,
            ));
        }

        let layout_name: Option<&String> = match sidecar_value.layout.as_ref() {
            Some(Some(name)) => Some(name),
            Some(None) => None,
            None => self.config.layout.as_ref(),
        };

        if layout_name.is_none() && !page_analysis.named_slots.is_empty() {
            diagnostics.push(Diagnostic::new(
                &task.logical_path,
                1,
                1,
                "page has top-level `<template slot=\"...\">` but no layout is selected",
            ));
            return;
        }

        if let Some(name) = layout_name {
            if is_full_document(&page_analysis.template) {
                diagnostics.push(Diagnostic::new(
                    &task.logical_path,
                    1,
                    1,
                    "full-document pages cannot use a layout",
                ));
                return;
            }

            let layout_path = self.root.join("layouts").join(format!("{name}.html"));
            let layout_relative = self.strip_root(&layout_path);
            match Template::parse_file_with_aliases(&layout_path, &self.config.aliases) {
                Ok(layout) => {
                    if self.config.prop_check == PropCheck::Strict {
                        diagnostics.extend(prop_ops::check(&layout, &props, &layout_relative));
                    }
                }
                Err(err) => {
                    diagnostics.push(Diagnostic::new(
                        &task.logical_path,
                        1,
                        1,
                        format!(
                            "missing layout `{}` at `{}`",
                            name,
                            layout_relative.display()
                        ),
                    ));
                    diagnostics.extend(
                        err.diagnostics
                            .into_iter()
                            .map(|d| self.strip_root_diagnostic(d)),
                    );
                }
            }
        }
    }

    fn check_markdown_page(&self, task: &RenderTask, diagnostics: &mut Vec<Diagnostic>) {
        let md_path = self.root.join(&task.template_path);
        let md_source = match self.read_file(&md_path) {
            Ok(source) => source,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };

        let parsed = match crate::site::markdown::parse(&md_source, &md_path) {
            Ok(parsed) => parsed,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };

        let sidecar_value = match self
            .parse_sidecar_layout_from_source(&task.logical_path, task.sidecar.as_deref())
        {
            Ok(value) => value,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };

        let props = match self.markdown_props(&task.logical_path, &parsed, &sidecar_value) {
            Ok(props) => props,
            Err(err) => {
                diagnostics.push(self.prop_error_diagnostic(&task.logical_path, err));
                return;
            }
        };

        if self.config.prop_check == PropCheck::Strict {
            if let Ok(Some(layout_name)) = crate::site::pipeline::render::select_markdown_layout(
                &parsed,
                &sidecar_value,
                self.config.layout.as_ref(),
                &md_path,
            ) {
                let layout_path = self
                    .root
                    .join("layouts")
                    .join(format!("{layout_name}.html"));
                let layout_relative = self.strip_root(&layout_path);
                match Template::parse_file_with_aliases(&layout_path, &self.config.aliases) {
                    Ok(layout) => {
                        diagnostics.extend(prop_ops::check(&layout, &props, &layout_relative));
                    }
                    Err(err) => {
                        diagnostics.push(Diagnostic::new(
                            &task.logical_path,
                            1,
                            1,
                            format!(
                                "missing layout `{}` at `{}`",
                                layout_name,
                                layout_relative.display()
                            ),
                        ));
                        diagnostics.extend(
                            err.diagnostics
                                .into_iter()
                                .map(|d| self.strip_root_diagnostic(d)),
                        );
                    }
                }
            }
        }
    }

    /// Build the site to the configured output directory.
    pub fn build(&self, options: &BuildOptions) -> Result<BuildReport, SiteError> {
        let out = options.out.as_ref().unwrap_or(&self.config.out);

        validate_out(&self.root, out)?;

        let out = self.root.join(out);

        let mut diagnostics = Vec::new();

        let tasks = match self.collect_render_tasks() {
            Ok(tasks) => tasks,
            Err(err) => {
                diagnostics.push(err);
                return Err(SiteError::Diagnostics(diagnostics));
            }
        };

        let components_root = self.root.join("components");
        let mut manifest = crate::site::assets::AssetManifest::build(
            &self.root,
            &components_root,
            &self.index.static_files,
        )?;
        let image_variants = crate::site::images::process_images(&self.root, &self.config.images)?;
        manifest.add_image_variants(&image_variants);
        let asset_functions = Rc::new(crate::site::assets::AssetFunctions::new(
            manifest.clone(),
            self.config.url_style,
        ));

        let mut static_queue: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut image_queue: Vec<(PathBuf, Vec<u8>)> = Vec::new();
        let mut output_paths: BTreeSet<PathBuf> = BTreeSet::new();
        let mut island_defs: BTreeMap<String, Rc<ComponentDef>> = BTreeMap::new();

        let (rendered_pages, mut render_diagnostics) =
            crate::site::pipeline::render::render_pages(self, &tasks, &asset_functions);
        diagnostics.append(&mut render_diagnostics);

        for page in &rendered_pages {
            let output_path = out.join(&page.output_path);
            if !insert_output_path(&mut output_paths, &output_path) {
                diagnostics.push(Diagnostic::new(
                    &page.output_path,
                    1,
                    1,
                    format!("output collision at `{}`", output_path.display()),
                ));
            }
            island_defs.extend(page.island_defs.clone());
        }

        for (relative, source) in &self.index.static_files {
            let logical = format!("/{}", posix_path(relative));
            let Some(hashed_url) = manifest.logical_urls().get(&logical) else {
                diagnostics.push(Diagnostic::new(
                    relative,
                    1,
                    1,
                    format!("cannot hash static file `{}`", relative.display()),
                ));
                continue;
            };
            let output_path = out.join(hashed_url.trim_start_matches('/'));

            if !insert_output_path(&mut output_paths, &output_path) {
                diagnostics.push(Diagnostic::new(
                    relative,
                    1,
                    1,
                    format!("output collision at `{}`", output_path.display()),
                ));
                continue;
            }

            static_queue.push((output_path, source.clone()));
        }

        for variant in &image_variants {
            let output_path = out.join(&variant.output_path);
            if !insert_output_path(&mut output_paths, &output_path) {
                diagnostics.push(Diagnostic::new(
                    &variant.output_path,
                    1,
                    1,
                    format!("output collision at `{}`", output_path.display()),
                ));
                continue;
            }
            image_queue.push((output_path, variant.bytes.clone()));
        }

        let mut page_islands: Vec<BTreeSet<String>> = Vec::with_capacity(rendered_pages.len());
        let mut all_islands: BTreeSet<String> = BTreeSet::new();
        let mut page_salt: Vec<SaltUsage> = Vec::with_capacity(rendered_pages.len());
        let mut any_salt = false;
        for page in &rendered_pages {
            let names = island_assets::collect_island_names_from_nodes(&page.nodes);
            for name in &names {
                all_islands.insert(name.clone());
            }
            page_islands.push(names);

            let salt = salt_assets::collect_usage_from_nodes(&page.nodes);
            any_salt |= !salt.is_empty();
            page_salt.push(salt);
        }

        let islands_dir = out.join("islands");

        /// Either a UTF-8 string or raw bytes for an island asset.
        enum IslandAsset {
            /// Text content, used for generated view modules.
            Content(String),

            /// Raw bytes, used for copied CSS/JS/runtime files.
            Bytes(Vec<u8>),
        }

        let mut island_queue: Vec<(PathBuf, IslandAsset)> = Vec::new();
        let mut islands_with_css: BTreeSet<String> = BTreeSet::new();
        let mut islands_with_js: BTreeSet<String> = BTreeSet::new();

        for name in &all_islands {
            let Some(def) = island_defs.get(name) else {
                diagnostics.push(Diagnostic::new(
                    Path::new("components"),
                    1,
                    1,
                    format!("island `{name}` has no matching component"),
                ));
                continue;
            };

            let view_path = islands_dir.join(format!("{name}.view.js"));
            if !insert_output_path(&mut output_paths, &view_path) {
                diagnostics.push(Diagnostic::new(
                    self.strip_root(&def.path),
                    1,
                    1,
                    format!("output collision at `{}`", view_path.display()),
                ));
                continue;
            }

            match island_assets::generate_view(&def.template) {
                Ok(js) => island_queue.push((view_path, IslandAsset::Content(js))),
                Err(err) => {
                    diagnostics.push(Diagnostic::new(
                        self.strip_root(&def.path),
                        1,
                        1,
                        format!("cannot generate JS view for island `{name}`: {err}"),
                    ));
                }
            }

            let css_path = def.path.with_extension("css");
            if css_path.is_file() {
                let output_path = islands_dir.join(format!("{name}.css"));
                if insert_output_path(&mut output_paths, &output_path) {
                    match std::fs::read(&css_path) {
                        Ok(bytes) => {
                            islands_with_css.insert(name.clone());
                            island_queue.push((output_path, IslandAsset::Bytes(bytes)));
                        }
                        Err(err) => {
                            diagnostics.push(Diagnostic::new(
                                self.strip_root(&css_path),
                                1,
                                1,
                                format!("cannot read island CSS: {err}"),
                            ));
                        }
                    }
                } else {
                    diagnostics.push(Diagnostic::new(
                        self.strip_root(&css_path),
                        1,
                        1,
                        format!("output collision at `{}`", output_path.display()),
                    ));
                }
            }

            let (_, js_asset) = island_assets::island_sibling_assets(&def.path);
            if let Some(js_asset) = js_asset {
                let output_path = islands_dir.join(format!("{name}.js"));
                if insert_output_path(&mut output_paths, &output_path) {
                    if js_asset.is_typescript() {
                        match std::fs::read_to_string(js_asset.path()) {
                            Ok(source) => {
                                match crate::ts_compile::compile_typescript_to_javascript(
                                    &source,
                                    js_asset.path(),
                                ) {
                                    Ok(js) => {
                                        islands_with_js.insert(name.clone());
                                        island_queue.push((output_path, IslandAsset::Content(js)));
                                    }
                                    Err(err) => {
                                        diagnostics.push(Diagnostic::new(
                                            self.strip_root(js_asset.path()),
                                            1,
                                            1,
                                            format!("cannot compile island TypeScript: {err}"),
                                        ));
                                    }
                                }
                            }
                            Err(err) => {
                                diagnostics.push(Diagnostic::new(
                                    self.strip_root(js_asset.path()),
                                    1,
                                    1,
                                    format!("cannot read island TypeScript: {err}"),
                                ));
                            }
                        }
                    } else {
                        match std::fs::read(js_asset.path()) {
                            Ok(bytes) => {
                                islands_with_js.insert(name.clone());
                                island_queue.push((output_path, IslandAsset::Bytes(bytes)));
                            }
                            Err(err) => {
                                diagnostics.push(Diagnostic::new(
                                    self.strip_root(js_asset.path()),
                                    1,
                                    1,
                                    format!("cannot read island JS: {err}"),
                                ));
                            }
                        }
                    }
                } else {
                    diagnostics.push(Diagnostic::new(
                        self.strip_root(js_asset.path()),
                        1,
                        1,
                        format!("output collision at `{}`", output_path.display()),
                    ));
                }
            }
        }

        if !all_islands.is_empty() {
            for (file, bytes) in island_assets::RUNTIME_MODULES {
                let path = islands_dir.join(file);
                if !insert_output_path(&mut output_paths, &path) {
                    diagnostics.push(Diagnostic::new(
                        Path::new("islands"),
                        1,
                        1,
                        format!("output collision at `{}`", path.display()),
                    ));
                    continue;
                }
                island_queue.push((path, IslandAsset::Bytes(bytes.to_vec())));
            }
        }

        let mut salt_bundles: BTreeMap<String, (PathBuf, SaltUsage)> = BTreeMap::new();
        if any_salt {
            for salt in &page_salt {
                if salt.is_empty() {
                    continue;
                }
                let hash = salt.hash();
                if salt_bundles.contains_key(&hash) {
                    continue;
                }
                let name = salt_assets::bundle_name(salt);
                let path = out.join(&name);
                if !insert_output_path(&mut output_paths, &path) {
                    diagnostics.push(Diagnostic::new(
                        Path::new(&name),
                        1,
                        1,
                        format!("output collision at `{}`", path.display()),
                    ));
                    continue;
                }
                salt_bundles.insert(hash, (path, salt.clone()));
            }
        }

        let mut page_component_tags: Vec<(BTreeSet<String>, BTreeSet<String>)> =
            Vec::with_capacity(rendered_pages.len());
        type PageComponentDefs = (
            BTreeMap<String, Rc<ComponentDef>>,
            BTreeMap<String, Rc<ComponentDef>>,
        );
        let page_components: Vec<PageComponentDefs> = rendered_pages
            .iter()
            .map(|page| (page.island_defs.clone(), page.regular_defs.clone()))
            .collect();
        let mut component_assets_to_write: BTreeMap<PathBuf, String> = BTreeMap::new();

        let mut theme_links = String::new();
        let mut theme_files_to_copy: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
        for path in &self.config.theme {
            let relative = match path.strip_prefix(&self.root) {
                Ok(rel) => rel,
                Err(_) => {
                    diagnostics.push(Diagnostic::new(
                        path,
                        1,
                        1,
                        format!("theme path `{}` is outside the site root", path.display()),
                    ));
                    continue;
                }
            };
            if !path.is_file() {
                diagnostics.push(Diagnostic::new(
                    relative,
                    1,
                    1,
                    format!("theme file `{}` does not exist", relative.display()),
                ));
                continue;
            }
            let href = format!("/{}", relative.to_string_lossy().replace('\\', "/"));
            theme_links.push_str(&format!("<link rel=\"stylesheet\" href=\"{href}\">\n"));
            let dst = out.join(relative);
            if !insert_output_path(&mut output_paths, &dst) {
                diagnostics.push(Diagnostic::new(
                    relative,
                    1,
                    1,
                    format!("output collision at `{}`", dst.display()),
                ));
            } else {
                theme_files_to_copy.insert(dst, path.clone());
            }
        }

        let mut tokens_path: Option<PathBuf> = None;
        let mut tokens_content: Option<String> = None;

        let design_path = self
            .config
            .design
            .system
            .clone()
            .unwrap_or_else(|| self.root.join("DESIGN.md"));
        let design_css = match crate::site::design::DesignSystem::load(&design_path) {
            Ok(Some(design)) => Some(design.to_css()),
            Ok(None) => None,
            Err(err) => {
                diagnostics.push(Diagnostic::new(
                    self.strip_root(&design_path),
                    1,
                    1,
                    format!("cannot load design system: {err}"),
                ));
                None
            }
        };

        let mut token_parts: Vec<String> = Vec::new();
        if !self.config.css.tokens.is_empty() {
            token_parts.push(crate::site::css::generate_tokens_css(
                &self.config.css.tokens,
            ));
        }
        if let Some(css) = design_css {
            token_parts.push(css);
        }

        if !token_parts.is_empty() {
            let content = token_parts.join("\n\n");
            let dst = out.join("insular-tokens.css");
            if !insert_output_path(&mut output_paths, &dst) {
                diagnostics.push(Diagnostic::new(
                    Path::new("insular.json"),
                    1,
                    1,
                    format!("output collision at `{}`", dst.display()),
                ));
            } else {
                theme_links.insert_str(
                    0,
                    "<link rel=\"stylesheet\" href=\"/insular-tokens.css\">\n",
                );
                tokens_path = Some(dst);
                tokens_content = Some(content);
            }
        }

        for (island_defs, regular_defs) in &page_components {
            let (css_stems, js_stems) =
                component_assets::regular_asset_stems(island_defs, regular_defs, &components_root);
            let mut css_urls: BTreeSet<String> = BTreeSet::new();
            let mut js_urls: BTreeSet<String> = BTreeSet::new();

            for (stem, def) in &css_stems {
                let Some(url) = manifest.component_url(&format!("{stem}.css")) else {
                    diagnostics.push(Diagnostic::new(
                        &def.path,
                        1,
                        1,
                        format!("cannot hash component CSS `{stem}.css`"),
                    ));
                    continue;
                };
                css_urls.insert(url.to_string());

                let src = component_assets::sibling_assets(def).0.unwrap();
                let dst = out.join(url.trim_start_matches('/'));
                if !insert_output_path(&mut output_paths, &dst) {
                    diagnostics.push(Diagnostic::new(
                        &def.path,
                        1,
                        1,
                        format!("output collision at `{}`", dst.display()),
                    ));
                    continue;
                }
                let css_relative = self.strip_root(&src);
                let content = match std::fs::read_to_string(&src) {
                    Ok(content) => {
                        let rewritten =
                            crate::site::css::rewrite_urls(&content, &css_relative, &manifest);
                        let scoped = match &def.scope_class {
                            Some(scope_class) => {
                                match crate::site::css::scope_css(&rewritten, scope_class) {
                                    Ok(scoped) => scoped,
                                    Err(err) => {
                                        diagnostics.push(Diagnostic::new(
                                            self.strip_root(&src),
                                            1,
                                            1,
                                            format!("cannot scope component CSS: {err}"),
                                        ));
                                        continue;
                                    }
                                }
                            }
                            None => rewritten,
                        };
                        manifest.rewrite_refs(&scoped)
                    }
                    Err(err) => {
                        diagnostics.push(Diagnostic::new(
                            self.strip_root(&src),
                            1,
                            1,
                            format!("cannot read component CSS: {err}"),
                        ));
                        continue;
                    }
                };
                component_assets_to_write.insert(dst, content);
            }

            for (stem, def) in &js_stems {
                let Some(url) = manifest.component_url(&format!("{stem}.js")) else {
                    diagnostics.push(Diagnostic::new(
                        &def.path,
                        1,
                        1,
                        format!("cannot hash component JS `{stem}.js`"),
                    ));
                    continue;
                };
                js_urls.insert(url.to_string());

                let js_asset = component_assets::sibling_assets(def).1.unwrap();
                let dst = out.join(url.trim_start_matches('/'));
                if !insert_output_path(&mut output_paths, &dst) {
                    diagnostics.push(Diagnostic::new(
                        &def.path,
                        1,
                        1,
                        format!("output collision at `{}`", dst.display()),
                    ));
                    continue;
                }
                let js_logical = format!("/components/{stem}.js");
                let content = if js_asset.is_typescript() {
                    match manifest.compiled_js(&js_logical) {
                        Some(content) => content.to_string(),
                        None => {
                            diagnostics.push(Diagnostic::new(
                                self.strip_root(js_asset.path()),
                                1,
                                1,
                                format!("cannot find compiled component JS for `{stem}`"),
                            ));
                            continue;
                        }
                    }
                } else {
                    match std::fs::read_to_string(js_asset.path()) {
                        Ok(content) => content,
                        Err(err) => {
                            diagnostics.push(Diagnostic::new(
                                self.strip_root(js_asset.path()),
                                1,
                                1,
                                format!("cannot read component JS: {err}"),
                            ));
                            continue;
                        }
                    }
                };
                component_assets_to_write.insert(dst, manifest.rewrite_refs(&content));
            }

            page_component_tags.push((css_urls, js_urls));
        }

        if !diagnostics.is_empty() {
            return Err(SiteError::Diagnostics(diagnostics));
        }

        if options.dry_run {
            return Ok(BuildReport {
                pages: tasks.len(),
                assets: self.index.static_files.len() + image_variants.len(),
                islands: all_islands.len(),
                out,
            });
        }

        if options.clean && out.exists() {
            std::fs::remove_dir_all(&out)
                .map_err(|err| SiteError::Io(format!("cannot clean out: {err}")))?;
        }

        std::fs::create_dir_all(&out)
            .map_err(|err| SiteError::Io(format!("cannot create out: {err}")))?;

        for (dst, src) in &theme_files_to_copy {
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
            }
            let css_relative = self.strip_root(src);
            let content = std::fs::read_to_string(src)
                .map_err(|err| SiteError::Io(format!("cannot read theme file: {err}")))?;
            let content = crate::site::css::rewrite_urls(&content, &css_relative, &manifest);
            std::fs::write(dst, content)
                .map_err(|err| SiteError::Io(format!("cannot write theme file: {err}")))?;
        }

        if let (Some(dst), Some(content)) = (&tokens_path, &tokens_content) {
            std::fs::write(dst, content)
                .map_err(|err| SiteError::Io(format!("cannot write tokens CSS: {err}")))?;
        }

        for (dst, content) in &component_assets_to_write {
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
            }
            std::fs::write(dst, content)
                .map_err(|err| SiteError::Io(format!("cannot write component asset: {err}")))?;
        }

        for (((page, names), salt), (css_tags, js_tags)) in rendered_pages
            .into_iter()
            .zip(page_islands.into_iter())
            .zip(page_salt.into_iter())
            .zip(page_component_tags.into_iter())
        {
            let path = out.join(&page.output_path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
            }

            let mut html = page.html;
            if !css_tags.is_empty() || !js_tags.is_empty() {
                html = component_assets::inject_component_assets(&html, &css_tags, &js_tags);
            }

            let html = if theme_links.is_empty() {
                html
            } else {
                inject_theme_links(&html, &theme_links)
            };

            let html = if names.is_empty() {
                html
            } else {
                island_assets::inject_island_assets(
                    &html,
                    &names,
                    &islands_with_css,
                    &islands_with_js,
                    "/islands/",
                )
            };

            let html = if salt.is_empty() {
                html
            } else {
                let hash = salt.hash();
                let src = salt_bundles
                    .get(&hash)
                    .map(|(path, _)| format!("/{}", path.file_name().unwrap().to_string_lossy()))
                    .unwrap_or_else(|| "/salt.js".to_string());
                salt_assets::inject_salt_script(&html, &src)
            };

            let html = manifest.rewrite_refs(&html);

            std::fs::write(&path, html)
                .map_err(|err| SiteError::Io(format!("cannot write page: {err}")))?;

            if self.config.markdown_output {
                if let Some(body) = page.markdown_body {
                    let md_path = path.with_extension("md");
                    std::fs::write(&md_path, body).map_err(|err| {
                        SiteError::Io(format!("cannot write markdown page: {err}"))
                    })?;
                }
            }
        }

        if !options.dry_run {
            generate_sitemap_and_robots(&out, &self.config.site, &tasks, self.config.url_style)?;
            manifest.write_assets_json(&out)?;
        }

        for (path, usage) in salt_bundles.values() {
            let bundle = salt_assets::generate_bundle(usage);
            std::fs::write(path, bundle)
                .map_err(|err| SiteError::Io(format!("cannot write salt bundle: {err}")))?;
        }

        for (path, source) in static_queue {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
            }

            std::fs::copy(&source, &path)
                .map_err(|err| SiteError::Io(format!("cannot copy static file: {err}")))?;
        }

        for (path, bytes) in image_queue {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
            }

            std::fs::write(&path, bytes)
                .map_err(|err| SiteError::Io(format!("cannot write image variant: {err}")))?;
        }

        for (path, asset) in island_queue {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
            }

            match asset {
                IslandAsset::Content(text) => std::fs::write(&path, text)
                    .map_err(|err| SiteError::Io(format!("cannot write island asset: {err}")))?,
                IslandAsset::Bytes(bytes) => std::fs::write(&path, bytes)
                    .map_err(|err| SiteError::Io(format!("cannot write island asset: {err}")))?,
            }
        }

        Ok(BuildReport {
            pages: tasks.len(),
            assets: self.index.static_files.len(),
            islands: all_islands.len(),
            out,
        })
    }

    fn collect_render_tasks(&self) -> Result<Vec<RenderTask>, Diagnostic> {
        let mut tasks = Vec::new();

        for (page_path, entry) in &self.index.pages {
            tasks.push(RenderTask {
                logical_path: page_path.clone(),
                template_path: page_path.clone(),
                sidecar: entry.sidecar.clone(),
                source: RenderSource::Html,
            });
        }

        for (page_path, entry) in &self.index.content {
            tasks.push(RenderTask {
                logical_path: page_path.clone(),
                template_path: page_path.clone(),
                sidecar: entry.sidecar.clone(),
                source: RenderSource::Markdown,
            });
        }

        for (page_path, entry) in &self.index.dynamic_pages {
            let routes = parse_dynamic_routes(page_path, &entry.sidecar)?;
            let mut seen: BTreeSet<String> = BTreeSet::new();
            for route in routes {
                let key = route.canonical_key();
                if !seen.insert(key.clone()) {
                    return Err(Diagnostic::new(
                        page_path,
                        1,
                        1,
                        format!("duplicate dynamic route params `{key}`"),
                    ));
                }
                let logical_path = substitute_dynamic_path(page_path, &route.params)?;
                tasks.push(RenderTask {
                    logical_path,
                    template_path: page_path.clone(),
                    sidecar: Some(build_synthetic_sidecar(&route)),
                    source: RenderSource::Html,
                });
            }
        }

        Ok(tasks)
    }

    pub(crate) fn parse_sidecar_layout(
        &self,
        page_path: &Path,
        entry: &PageEntry,
    ) -> Result<SidecarValue, Diagnostic> {
        self.parse_sidecar_layout_from_source(page_path, entry.sidecar.as_deref())
    }

    pub(crate) fn parse_sidecar_layout_from_source(
        &self,
        page_path: &Path,
        sidecar: Option<&str>,
    ) -> Result<SidecarValue, Diagnostic> {
        let mut value = SidecarValue {
            layout: None,
            object: Value::Map(BTreeMap::new()),
        };

        if let Some(source) = sidecar {
            let parsed = insular_core::json::decode(source).map_err(|err| {
                Diagnostic::new(page_path, 1, 1, format!("sidecar JSON error: {err}"))
            })?;

            let Value::Map(map) = parsed else {
                return Err(Diagnostic::new(
                    page_path,
                    1,
                    1,
                    "sidecar must be a JSON object",
                ));
            };

            if let Some(layout) = map.get("layout") {
                value.layout = match layout {
                    Value::Null => Some(None),
                    Value::Str(name) => Some(Some(name.to_string())),
                    _ => {
                        return Err(Diagnostic::new(
                            page_path,
                            1,
                            1,
                            "sidecar `layout` must be a string or null",
                        ));
                    }
                };
            }

            value.object = Value::Map(map);
        }

        Ok(value)
    }

    pub(crate) fn page_props(
        &self,
        page_path: &Path,
        entry: &PageEntry,
        sidecar_value: &SidecarValue,
    ) -> Result<insular_core::Props, PropError> {
        let _ = sidecar_value;
        let url = page_url(page_path, self.config.url_style, &self.config.site);
        let mut page_map = BTreeMap::new();
        page_map.insert("path".to_string(), Value::from(posix_path(page_path)));
        page_map.insert("url".to_string(), Value::from(url));
        let page = Value::Map(page_map);

        let sidecar_source = entry.sidecar.as_deref();
        prop_ops::merge(
            &self.config.site,
            &self.index.data,
            &self.collections,
            sidecar_source,
            page,
            page_path,
        )
    }

    pub(crate) fn markdown_props(
        &self,
        page_path: &Path,
        parsed: &crate::site::markdown::ParsedMarkdown,
        sidecar_value: &SidecarValue,
    ) -> Result<insular_core::Props, PropError> {
        let url = page_url(page_path, self.config.url_style, &self.config.site);
        let mut page_map = BTreeMap::new();
        page_map.insert("path".to_string(), Value::from(posix_path(page_path)));
        page_map.insert("url".to_string(), Value::from(url));
        page_map.insert("content".to_string(), Value::from(parsed.body_html.clone()));
        page_map.insert(
            "markdown".to_string(),
            Value::from(parsed.body_markdown.clone()),
        );
        let page = Value::Map(page_map);

        let mut merged = parsed.frontmatter.clone();
        if let Value::Map(map) = &sidecar_value.object {
            for (key, value) in map {
                merged.insert(key.clone(), value.clone());
            }
        }
        let sidecar_source = insular_core::json::encode(&Value::Map(merged));

        prop_ops::merge(
            &self.config.site,
            &self.index.data,
            &self.collections,
            Some(&sidecar_source),
            page,
            page_path,
        )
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
}

pub(crate) struct SidecarValue {
    pub(crate) layout: Option<Option<String>>,
    object: Value,
}

fn parse_collections(
    _root: &Path,
    index: &SiteIndex,
    url_style: UrlStyle,
    site: &Value,
) -> Result<BTreeMap<String, Vec<Value>>, SiteError> {
    let mut collections: BTreeMap<String, Vec<Value>> = BTreeMap::new();

    for (name, records) in &index.collections {
        let mut parsed = Vec::with_capacity(records.len());
        for (path, source) in records {
            let value = insular_core::json::decode(source).map_err(|err| {
                SiteError::Diagnostics(vec![Diagnostic::new(
                    path,
                    1,
                    1,
                    format!("collection record JSON error: {err}"),
                )])
            })?;

            if !matches!(value, Value::Map(_)) {
                return Err(SiteError::Diagnostics(vec![Diagnostic::new(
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
            SiteError::Diagnostics(vec![Diagnostic::new(
                relative,
                1,
                1,
                format!("cannot read markdown content page: {err}"),
            )])
        })?;

        let parsed = crate::site::markdown::parse(&md_source, relative).map_err(|err| {
            SiteError::Diagnostics(vec![Diagnostic::new(
                relative,
                err.line,
                err.column,
                err.message,
            )])
        })?;

        let mut record = parsed.frontmatter;
        record.insert(
            "url".to_string(),
            Value::from(page_url(relative, url_style, site)),
        );
        record.insert("path".to_string(), Value::from(posix_path(relative)));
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

fn parse_dynamic_routes(
    page_path: &Path,
    sidecar_source: &str,
) -> Result<Vec<DynamicRoute>, Diagnostic> {
    let parsed = insular_core::json::decode(sidecar_source).map_err(|err| {
        Diagnostic::new(
            page_path,
            1,
            1,
            format!("dynamic route sidecar must be a JSON array: {err}"),
        )
    })?;

    let Value::List(entries) = parsed else {
        return Err(Diagnostic::new(
            page_path,
            1,
            1,
            "dynamic route sidecar must be a JSON array",
        ));
    };

    let expected = expected_dynamic_params(page_path);
    let mut routes = Vec::with_capacity(entries.len());

    for entry in entries {
        let Value::Map(map) = entry else {
            return Err(Diagnostic::new(
                page_path,
                1,
                1,
                "dynamic route sidecar entries must be objects",
            ));
        };

        let params_value = map.get("params").ok_or_else(|| {
            Diagnostic::new(
                page_path,
                1,
                1,
                "dynamic route sidecar entry is missing `params`",
            )
        })?;

        let Value::Map(params_map) = params_value else {
            return Err(Diagnostic::new(
                page_path,
                1,
                1,
                "dynamic route `params` must be an object",
            ));
        };

        let mut params = BTreeMap::new();
        for (name, value) in params_map {
            let Value::Str(v) = value else {
                return Err(Diagnostic::new(
                    page_path,
                    1,
                    1,
                    format!("dynamic route param `{name}` must be a string"),
                ));
            };
            validate_dynamic_param_value(page_path, name, v.as_ref())?;
            params.insert(name.clone(), v.to_string());
        }

        for name in &expected {
            if !params.contains_key(name) {
                return Err(Diagnostic::new(
                    page_path,
                    1,
                    1,
                    format!("dynamic route entry is missing param `{name}`"),
                ));
            }
        }

        let props = match map.get("props") {
            Some(Value::Map(props_map)) => props_map.clone(),
            Some(_) => {
                return Err(Diagnostic::new(
                    page_path,
                    1,
                    1,
                    "dynamic route `props` must be an object",
                ));
            }
            None => BTreeMap::new(),
        };

        routes.push(DynamicRoute { params, props });
    }

    Ok(routes)
}

fn expected_dynamic_params(path: &Path) -> Vec<String> {
    let mut params = Vec::new();
    let total = path.components().count();
    for (i, component) in path.components().enumerate() {
        let name = component.as_os_str().to_string_lossy();
        let is_last = i == total - 1;
        let candidate: std::borrow::Cow<'_, str> = if is_last {
            Path::new(&*name)
                .file_stem()
                .map(|s| s.to_string_lossy())
                .unwrap_or(name.clone())
        } else {
            name.clone()
        };
        if let Some(inner) = candidate
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
        {
            params.push(inner.to_string());
        }
    }
    params
}

fn substitute_dynamic_path(
    template_path: &Path,
    params: &BTreeMap<String, String>,
) -> Result<PathBuf, Diagnostic> {
    let mut result = PathBuf::new();
    let total = template_path.components().count();

    for (i, component) in template_path.components().enumerate() {
        let name = component.as_os_str().to_string_lossy();
        let is_last = i == total - 1;

        if is_last {
            let stem = Path::new(&*name).file_stem().map(|s| s.to_string_lossy());
            let ext = Path::new(&*name).extension().map(|s| s.to_string_lossy());
            if let Some(inner) = stem
                .as_deref()
                .and_then(|s| s.strip_prefix('[').and_then(|s| s.strip_suffix(']')))
            {
                let value = params.get(inner).ok_or_else(|| {
                    Diagnostic::new(
                        template_path,
                        1,
                        1,
                        format!("missing dynamic route param `{inner}`"),
                    )
                })?;
                validate_dynamic_param_value(template_path, inner, value)?;
                let new_name = if let Some(ext) = ext {
                    format!("{value}.{ext}")
                } else {
                    value.clone()
                };
                result.push(new_name);
            } else {
                result.push(component.as_os_str());
            }
        } else if let Some(inner) = name.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let value = params.get(inner).ok_or_else(|| {
                Diagnostic::new(
                    template_path,
                    1,
                    1,
                    format!("missing dynamic route param `{inner}`"),
                )
            })?;
            validate_dynamic_param_value(template_path, inner, value)?;
            result.push(value);
        } else {
            result.push(component.as_os_str());
        }
    }

    Ok(result)
}

fn validate_dynamic_param_value(
    page_path: &Path,
    name: &str,
    value: &str,
) -> Result<(), Diagnostic> {
    if value.contains('/') || value.contains('\\') || value == ".." {
        return Err(Diagnostic::new(
            page_path,
            1,
            1,
            format!("dynamic route param `{name}` value `{value}` contains `/` or `..`"),
        ));
    }
    if !value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '~')
    {
        return Err(Diagnostic::new(
            page_path,
            1,
            1,
            format!("dynamic route param `{name}` value `{value}` is not URL-safe"),
        ));
    }
    Ok(())
}

fn build_synthetic_sidecar(route: &DynamicRoute) -> String {
    let mut map = route.props.clone();
    for (name, value) in &route.params {
        map.insert(name.clone(), Value::from(value.clone()));
    }
    insular_core::json::encode(&Value::Map(map))
}

impl DynamicRoute {
    fn canonical_key(&self) -> String {
        self.params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// Options controlling a site build.
pub struct BuildOptions {
    /// Output directory override, relative to the site root.
    pub out: Option<PathBuf>,

    /// Whether to clean the output directory before writing.
    pub clean: bool,

    /// When `true`, no files are written and the build report is returned as
    /// if the build had succeeded.
    pub dry_run: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            out: None,
            clean: true,
            dry_run: false,
        }
    }
}

/// Report produced by a successful build.
#[derive(Debug)]
pub struct BuildReport {
    /// Number of pages written.
    pub pages: usize,

    /// Number of static assets copied.
    pub assets: usize,

    /// Number of distinct islands emitted.
    pub islands: usize,

    /// Absolute output directory.
    pub out: PathBuf,
}

/// Inject pre-built theme `<link>` tags into a rendered page.
///
/// The tags are inserted before `</head>` if present, otherwise prepended to
/// the HTML.
fn inject_theme_links(html: &str, theme_links: &str) -> String {
    let mut result = html.to_string();
    let head_lower = result.to_ascii_lowercase();
    if let Some(pos) = head_lower.find("</head>") {
        result.insert_str(pos, theme_links);
    } else {
        result.insert_str(0, theme_links);
    }
    result
}

pub(crate) fn is_full_document(template: &Template) -> bool {
    for root in template.nodes(&BTreeMap::new(), &Slots::default()) {
        match root {
            mrk::Node::Raw(text) => {
                let lower = text.to_ascii_lowercase();
                if lower.starts_with("<!doctype") {
                    return true;
                }
            }
            mrk::Node::Element(el) if el.name == "html" => return true,
            _ => {}
        }
    }

    false
}

fn page_url(page_path: &Path, url_style: UrlStyle, site: &Value) -> String {
    let base_url = match site.get("base_url") {
        Some(Value::Str(url)) => url.trim_end_matches('/').to_string(),
        _ => String::new(),
    };

    let url_path = url_for_page(page_path, url_style);

    if base_url.is_empty() {
        url_path
    } else {
        format!("{base_url}{url_path}")
    }
}

pub(crate) fn url_for_page(page_path: &Path, url_style: UrlStyle) -> String {
    let relative = strip_page_source_prefix(page_path);
    let relative_str = posix_path(&relative).trim_start_matches('/').to_string();
    let file_name = Path::new(&relative_str)
        .file_name()
        .and_then(|s| s.to_str());

    if relative_str == "404.html" {
        return "/404.html".to_string();
    }

    match url_style {
        UrlStyle::Pretty => {
            if file_name == Some("index.html") {
                format!("/{}", relative_str.strip_suffix("index.html").unwrap_or(""))
            } else if let Some(stem) = relative_str.strip_suffix(".html") {
                format!("/{stem}/")
            } else if let Some(stem) = relative_str.strip_suffix(".md") {
                format!("/{stem}/")
            } else {
                format!("/{relative_str}/")
            }
        }
        UrlStyle::File => {
            if relative_str == "index.html" {
                "/".to_string()
            } else if relative_str.ends_with(".md") {
                let stem = relative_str.strip_suffix(".md").unwrap_or(&relative_str);
                format!("/{stem}.html")
            } else {
                format!("/{relative_str}")
            }
        }
    }
}

fn strip_page_source_prefix(page_path: &Path) -> PathBuf {
    page_path
        .strip_prefix("pages")
        .or_else(|_| page_path.strip_prefix("content"))
        .unwrap_or(page_path)
        .to_path_buf()
}

pub(crate) fn output_path_for_page(page_path: &Path, url_style: UrlStyle) -> PathBuf {
    let relative = strip_page_source_prefix(page_path);
    let relative_str = posix_path(&relative);
    let relative_str = relative_str.trim_start_matches('/');
    let file_name = Path::new(relative_str).file_name().and_then(|s| s.to_str());

    if relative_str == "404.html" {
        return PathBuf::from("404.html");
    }

    match url_style {
        UrlStyle::Pretty => {
            if file_name == Some("index.html") {
                PathBuf::from(relative_str)
            } else if let Some(stem) = relative_str.strip_suffix(".html") {
                PathBuf::from(stem).join("index.html")
            } else if let Some(stem) = relative_str.strip_suffix(".md") {
                PathBuf::from(stem).join("index.html")
            } else {
                PathBuf::from(relative_str).join("index.html")
            }
        }
        UrlStyle::File => {
            if relative_str == "index.html" {
                PathBuf::from("index.html")
            } else if relative_str.ends_with(".md") {
                PathBuf::from(relative_str.strip_suffix(".md").unwrap_or(relative_str))
                    .with_extension("html")
            } else {
                PathBuf::from(relative_str)
            }
        }
    }
}

/// Generate `sitemap.xml` and `robots.txt` in the output directory.
///
/// If `site.url` is missing, generation is skipped and a warning is printed
/// to stderr.
fn generate_sitemap_and_robots(
    out: &Path,
    site: &Value,
    tasks: &[RenderTask],
    url_style: UrlStyle,
) -> Result<(), SiteError> {
    let Some(Value::Str(base_url)) = site.get("url") else {
        eprintln!("warning: `site.url` is missing; skipping sitemap and robots");
        return Ok(());
    };

    let base_url = base_url.trim_end_matches('/');
    let exclude_patterns = sitemap_exclude_patterns(site);

    let mut urls: BTreeSet<String> = BTreeSet::new();
    for task in tasks {
        let relative_url = page_url(&task.logical_path, url_style, site);
        let match_url = relative_url.trim_end_matches('/');
        if exclude_patterns
            .iter()
            .any(|pattern| matches_glob(match_url, pattern))
        {
            continue;
        }
        urls.insert(format!("{base_url}{relative_url}"));
    }

    let mut sitemap = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for url in &urls {
        sitemap.push_str("  <url>\n    <loc>");
        sitemap.push_str(&xml_escape(url));
        sitemap.push_str("</loc>\n  </url>\n");
    }
    sitemap.push_str("</urlset>\n");

    std::fs::write(out.join("sitemap.xml"), sitemap)
        .map_err(|err| SiteError::Io(format!("cannot write sitemap: {err}")))?;

    let mut robots = String::from("User-agent: *\n");
    for pattern in &exclude_patterns {
        if let Some(disallow) = disallow_for_robots(pattern) {
            robots.push_str(&format!("Disallow: {disallow}\n"));
        }
    }
    robots.push_str(&format!("Sitemap: {base_url}/sitemap.xml\n"));

    std::fs::write(out.join("robots.txt"), robots)
        .map_err(|err| SiteError::Io(format!("cannot write robots.txt: {err}")))?;

    Ok(())
}

/// Extract the `site.sitemap.exclude` glob patterns, if any.
fn sitemap_exclude_patterns(site: &Value) -> Vec<String> {
    let Some(Value::Map(map)) = site.get("sitemap") else {
        return Vec::new();
    };
    let Some(Value::List(list)) = map.get("exclude") else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|value| match value {
            Value::Str(pattern) => Some(pattern.to_string()),
            _ => None,
        })
        .collect()
}

/// Simple glob matching supporting `*` (any characters except `/`) and `**`
/// (any characters including `/`).
fn matches_glob(path: &str, pattern: &str) -> bool {
    matches_glob_chars(
        path.chars().collect::<Vec<_>>().as_slice(),
        pattern.chars().collect::<Vec<_>>().as_slice(),
    )
}

fn matches_glob_chars(path: &[char], pattern: &[char]) -> bool {
    let mut p = 0usize;
    let mut s = 0usize;
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while s < path.len() {
        if p < pattern.len() && (pattern[p] == path[s] || pattern[p] == '?') {
            p += 1;
            s += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            if p + 1 < pattern.len() && pattern[p + 1] == '*' {
                // `**` matches any sequence of characters, including `/`.
                // Consume the second star and attempt to match the rest.
                let rest = &pattern[p + 2..];
                for end in s..=path.len() {
                    if matches_glob_chars(&path[end..], rest) {
                        return true;
                    }
                }
                return false;
            }
            star_idx = Some(p);
            match_idx = s;
            p += 1;
        } else if let Some(star) = star_idx {
            if path[match_idx] == '/' {
                // Single `*` cannot cross a path separator.
                return false;
            }
            p = star + 1;
            match_idx += 1;
            s = match_idx;
        } else {
            return false;
        }
    }

    while p < pattern.len() && pattern[p] == '*' {
        if p + 1 < pattern.len() && pattern[p + 1] == '*' {
            p += 2;
        } else {
            p += 1;
        }
    }

    p == pattern.len()
}

/// Convert an exclude glob into a conservative `robots.txt` disallow line.
fn disallow_for_robots(pattern: &str) -> Option<String> {
    let trimmed = pattern.trim_start_matches('/');
    let prefix = trimmed.split('*').next().unwrap_or(trimmed);
    let prefix = prefix.trim_end_matches('/');
    if prefix.is_empty() {
        None
    } else {
        Some(format!("/{prefix}/"))
    }
}

/// Escape text for XML character data.
fn xml_escape(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '&' => "&amp;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&apos;".to_string(),
            _ => ch.to_string(),
        })
        .collect()
}

fn insert_output_path(paths: &mut BTreeSet<PathBuf>, path: &Path) -> bool {
    let normalized = normalize_path(path);
    paths.insert(normalized)
}

fn validate_out(root: &Path, out: &Path) -> Result<(), SiteError> {
    let absolute_root = normalize_path(
        &root
            .canonicalize()
            .map_err(|err| SiteError::Io(format!("cannot canonicalize root: {err}")))?,
    );

    let absolute_out = if out.is_absolute() {
        out.canonicalize().unwrap_or_else(|_| normalize_path(out))
    } else {
        normalize_path(&absolute_root.join(out))
    };

    if !absolute_out.starts_with(&absolute_root) {
        return Err(SiteError::Io(format!(
            "out `{}` resolves outside the site root",
            out.display()
        )));
    }

    if absolute_out == absolute_root {
        return Err(SiteError::Io(format!(
            "out `{}` resolves to the site root",
            out.display()
        )));
    }

    if absolute_out.join(".git").is_dir() {
        return Err(SiteError::Io(format!(
            "out `{}` contains a `.git` directory",
            out.display()
        )));
    }

    if absolute_out == Path::new("/") {
        return Err(SiteError::Io(
            "out resolves to the filesystem root".to_string(),
        ));
    }

    if let Some(home) = std::env::var_os("HOME") {
        if absolute_out == Path::new(&home) {
            return Err(SiteError::Io(
                "out resolves to the home directory".to_string(),
            ));
        }
    }

    Ok(())
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut stack: Vec<std::ffi::OsString> = Vec::new();

    for component in path.components() {
        match component {
            std::path::Component::Normal(part) => stack.push(part.to_os_string()),
            std::path::Component::ParentDir => {
                if !stack.is_empty() {
                    stack.pop();
                }
            }
            std::path::Component::RootDir => {
                stack.clear();
                stack.push(std::ffi::OsString::from("/"));
            }
            std::path::Component::CurDir => {}
            std::path::Component::Prefix(prefix) => {
                stack.clear();
                stack.push(prefix.as_os_str().to_os_string());
            }
        }
    }

    let mut result = PathBuf::new();
    for part in stack {
        result.push(part);
    }

    result
}

pub(crate) fn posix_path(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn make_temp() -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let pid = std::process::id();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();

        for _ in 0..1000 {
            let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("insular-build-test-{pid}-{nanos}-{counter}"));
            if std::fs::create_dir(&dir).is_ok() {
                return dir;
            }
        }

        panic!("cannot create a unique temporary directory")
    }

    fn write_file(dir: &Path, name: &str, content: &str) {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(content.as_bytes()).unwrap();
    }

    fn write_rgb_jpeg(dir: &Path, name: &str, width: u32, height: u32) {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();

        let mut img = image::RgbImage::new(width, height);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = image::Rgb([(x % 256) as u8, (y % 256) as u8, 128]);
        }

        let mut buf = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut buf),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        std::fs::write(&path, &buf).unwrap();
    }

    fn hashed_asset_url(out: &Path, logical: &str) -> Option<String> {
        let content = std::fs::read_to_string(out.join("assets.json")).ok()?;
        let value = insular_core::json::decode(&content).ok()?;
        match value.get(logical)? {
            insular_core::Value::Str(s) => Some(s.to_string()),
            _ => None,
        }
    }

    #[test]
    fn builds_page_with_sidecar_props() {
        let dir = make_temp();
        write_file(&dir, "pages/about.html", "<h1>{{ title }}</h1>");
        write_file(&dir, "pages/about.json", r#"{"title":"About"}"#);

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
        assert_eq!(output, "<h1>About</h1>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn layout_wraps_page_content() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
        write_file(&dir, "pages/index.html", "<p>Home</p>");
        write_file(
            &dir,
            "layouts/base.html",
            "<html><body><slot></slot></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert_eq!(output, "<html><body><p>Home</p></body></html>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn named_slot_fills_layout_slot() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
        write_file(
            &dir,
            "pages/index.html",
            "<template slot=\"aside\"><p>Aside</p></template><p>Home</p>",
        );
        write_file(
            &dir,
            "layouts/base.html",
            "<html><body><slot></slot><slot name=\"aside\"></slot></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert_eq!(output, "<html><body><p>Home</p><p>Aside</p></body></html>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn full_document_rejects_layout() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
        write_file(
            &dir,
            "pages/index.html",
            "<!DOCTYPE html><html><body><p>Home</p></body></html>",
        );
        write_file(
            &dir,
            "layouts/base.html",
            "<html><body><slot></slot></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn static_files_are_copied_with_content_hash() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<p>Home</p>");
        write_file(&dir, "static/style.css", "body{}");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let hashed = hashed_asset_url(&report.out, "/static/style.css").unwrap();
        assert!(report.out.join(hashed.trim_start_matches('/')).exists());
        let content =
            std::fs::read_to_string(report.out.join(hashed.trim_start_matches('/'))).unwrap();
        assert_eq!(content, "body{}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pretty_url_mapping() {
        assert_eq!(
            output_path_for_page(Path::new("pages/about.html"), UrlStyle::Pretty),
            PathBuf::from("about/index.html")
        );
        assert_eq!(
            output_path_for_page(Path::new("pages/index.html"), UrlStyle::Pretty),
            PathBuf::from("index.html")
        );
        assert_eq!(
            output_path_for_page(Path::new("pages/404.html"), UrlStyle::Pretty),
            PathBuf::from("404.html")
        );
    }

    #[test]
    fn file_url_mapping() {
        assert_eq!(
            output_path_for_page(Path::new("pages/about.html"), UrlStyle::File),
            PathBuf::from("about.html")
        );
    }

    #[test]
    fn theme_links_are_injected_into_every_page() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"theme": ["themes/acme.css"]}"#);
        write_file(&dir, "themes/acme.css", ":root { --color: red; }");
        write_file(
            &dir,
            "pages/index.html",
            "<html><head></head><body><p>Home</p></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains(r#"<link rel="stylesheet" href="/themes/acme.css">"#));
        assert!(
            output
                .find("<link rel=\"stylesheet\" href=\"/themes/acme.css\">")
                .unwrap()
                < output.find("</head>").unwrap()
        );
        assert!(report.out.join("themes/acme.css").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn multiple_theme_links_preserve_declared_order() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"theme": ["themes/primitives.css", "themes/acme.css"]}"#,
        );
        write_file(&dir, "themes/primitives.css", ":root { --a: 1; }");
        write_file(&dir, "themes/acme.css", ":root { --b: 2; }");
        write_file(
            &dir,
            "pages/index.html",
            "<html><head></head><body><p>Home</p></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        let primitives_pos = output.find("/themes/primitives.css").unwrap();
        let acme_pos = output.find("/themes/acme.css").unwrap();
        assert!(primitives_pos < acme_pos);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn generated_component_renders_with_and_without_theme_overrides() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"theme": ["themes/acme.css"]}"#);
        write_file(
            &dir,
            "themes/acme.css",
            ":root { --color-text-primary: #f90; }",
        );
        write_file(
            &dir,
            "components/my-card/my-card.html",
            "<div class=\"my-card\"><p>{{ message }}</p></div>",
        );
        write_file(
            &dir,
            "components/my-card/my-card.css",
            ".my-card { color: var(--my-card-color, var(--color-text-primary)); }",
        );
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/my-card/my-card.html\"><my-card message=\"hi\"></my-card>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let css_url = hashed_asset_url(&report.out, "/components/my-card/my-card.css").unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains("<link rel=\"stylesheet\" href=\"/themes/acme.css\">"));
        assert!(output.contains(&format!("<link rel=\"stylesheet\" href=\"{css_url}\">")));
        assert!(
            output.contains(
                "<div class=\"my-card\" data-insular-component=\"my-card\"><p>hi</p></div>"
            )
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_scope_component_adds_scope_class_and_prefixes_css() {
        let dir = make_temp();
        write_file(
            &dir,
            "components/button/button.config.json",
            r#"{"css":{"scope":"local"}}"#,
        );
        write_file(
            &dir,
            "components/button/button.html",
            "<button class=\"btn\">Click</button>",
        );
        write_file(
            &dir,
            "components/button/button.css",
            ".btn { color: red; } .btn:hover { color: blue; }",
        );
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/button/button.html\"><button></button>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains("data-insular-component=\"button\""));
        assert!(output.contains("insular-component-scope-"));
        assert!(output.contains("class=\"btn insular-component-scope-"));

        let css_url = hashed_asset_url(&report.out, "/components/button/button.css").unwrap();
        let css =
            std::fs::read_to_string(report.out.join(css_url.trim_start_matches('/'))).unwrap();
        assert!(css.contains(".insular-component-scope-"));
        assert!(css.contains(".btn"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_theme_file_produces_diagnostic() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"theme": ["themes/missing.css"]}"#);
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));
        let message = err.to_string();
        assert!(message.contains("themes/missing.css"));
        assert!(message.contains("does not exist"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_outside_out() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        let options = BuildOptions {
            out: Some(PathBuf::from("..")),
            ..Default::default()
        };

        let err = site.build(&options).unwrap_err();
        assert!(matches!(err, SiteError::Io(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn strict_prop_check_reports_missing_prop() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<h1>{{ title }}</h1>");

        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();

        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].message.contains("missing prop `title`"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn strict_null_prop_is_supplied() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            "<h1 :if=\"title\">{{ title }}</h1>",
        );
        write_file(&dir, "pages/index.json", r#"{"title":null}"#);

        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();

        assert!(diagnostics.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn layout_override_via_sidecar() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
        write_file(&dir, "pages/index.json", r#"{"layout":"wide"}"#);
        write_file(&dir, "pages/index.html", "<p>Home</p>");
        write_file(
            &dir,
            "layouts/base.html",
            "<html><body><slot></slot></body></html>",
        );
        write_file(&dir, "layouts/wide.html", "<div><slot></slot></div>");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert_eq!(output, "<div><p>Home</p></div>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sidecar_layout_null_opts_out() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
        write_file(&dir, "pages/index.json", r#"{"layout":null}"#);
        write_file(&dir, "pages/index.html", "<p>Home</p>");
        write_file(
            &dir,
            "layouts/base.html",
            "<html><body><slot></slot></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert_eq!(output, "<p>Home</p>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn base_url_includes_path() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"site":{"base_url":"https://example.com/blog"}}"#,
        );
        write_file(
            &dir,
            "pages/about.html",
            "<a href=\"{{ page.url }}\">link</a>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
        assert_eq!(
            output,
            "<a href=\"https://example.com/blog/about/\">link</a>"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn page_url_without_base_is_root_relative() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/about.html",
            "<a href=\"{{ page.url }}\">link</a>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
        assert_eq!(output, "<a href=\"/about/\">link</a>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn four_oh_four_keeps_filename() {
        let dir = make_temp();
        write_file(&dir, "pages/404.html", "<h1>Not found</h1>");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        assert!(report.out.join("404.html").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_layout_is_a_build_error() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn page_with_slot_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<slot></slot>");

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_analysis_writes_nothing() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<p>{{ missing }}</p>");

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));
        assert!(!dir.join("dist").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_clean_leaves_existing_files() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<p>Home</p>");
        write_file(&dir, "dist/old.txt", "old");

        let site = Site::load(&dir).unwrap();
        let options = BuildOptions {
            clean: false,
            ..Default::default()
        };
        site.build(&options).unwrap();

        assert!(dir.join("dist/old.txt").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_builds_are_byte_identical() {
        let dir = make_temp();
        write_file(&dir, "pages/about.html", "<h1>{{ title }}</h1>");
        write_file(&dir, "pages/about.json", r#"{"title":"About"}"#);
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        site.build(&BuildOptions::default()).unwrap();

        let first_index = std::fs::read_to_string(dir.join("dist/index.html")).unwrap();
        let first_about = std::fs::read_to_string(dir.join("dist/about/index.html")).unwrap();

        site.build(&BuildOptions::default()).unwrap();

        let second_index = std::fs::read_to_string(dir.join("dist/index.html")).unwrap();
        let second_about = std::fs::read_to_string(dir.join("dist/about/index.html")).unwrap();

        assert_eq!(first_index, second_index);
        assert_eq!(first_about, second_about);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_out_with_git_directory() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<p>Home</p>");
        std::fs::create_dir_all(dir.join("dist/.git")).unwrap();

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Io(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn check_clean_site_returns_empty() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        assert!(site.check().is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lenient_prop_check_allows_missing_props() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"prop_check":"lenient"}"#);
        write_file(&dir, "pages/index.html", "<p>{{ missing }}</p>");

        let site = Site::load(&dir).unwrap();
        assert!(site.check().is_empty());
        site.build(&BuildOptions::default()).unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn component_unknown_prop_is_lenient() {
        let dir = make_temp();
        write_file(&dir, "components/card.html", "<span>{{ unknown }}</span>");
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/card.html\"><card></card>",
        );

        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_import_in_page_reports_both_locations() {
        let dir = make_temp();
        write_file(&dir, "components/card.html", "<span></span>");
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/card.html\"><link rel=\"insular-import\" href=\"../components/card.html\"><card></card>",
        );

        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();
        assert!(!diagnostics.is_empty());

        let text: String = diagnostics
            .iter()
            .map(|d| {
                format!(
                    "{}:{}:{}: {}",
                    d.path.display(),
                    d.line,
                    d.column,
                    d.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("duplicate import for tag `card`"));
        assert!(text.contains("first imported at"));
        assert!(text.contains("pages/index.html"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sidecar_not_object_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<p>Home</p>");
        write_file(&dir, "pages/index.json", "[]");

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn layout_slot_fallback_renders() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
        write_file(&dir, "pages/index.html", "<p>Home</p>");
        write_file(
            &dir,
            "layouts/base.html",
            "<html><body><slot></slot><slot name=\"aside\"><p>Default</p></slot></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert_eq!(
            output,
            "<html><body><p>Home</p><p>Default</p></body></html>"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pretty_page_collision_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "pages/about.html", "<p>A</p>");
        write_file(&dir, "pages/about/index.html", "<p>B</p>");

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scaffold_site_builds() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"site": {"title": "New Site"}, "layout": "base", "url_style": "pretty", "prop_check": "strict"}"#,
        );
        write_file(&dir, "pages/index.json", r#"{"title": "Home"}"#);
        write_file(
            &dir,
            "pages/index.html",
            "<h1>{{ title }}</h1>\n<p>Welcome.</p>\n",
        );
        write_file(
            &dir,
            "layouts/base.html",
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head><title>{{ title }} · {{ site.title }}</title></head>\n<body><slot></slot></body>\n</html>\n",
        );

        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let report = site.build(&BuildOptions::default()).unwrap();
        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains("Home · New Site"), "{output}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn static_files_and_pages_with_overlapping_logical_paths_both_output() {
        let dir = make_temp();
        write_file(&dir, "pages/about.html", "<p>A</p>");
        write_file(&dir, "static/about/index.html", "B");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        assert!(report.out.join("about/index.html").exists());
        let hashed = hashed_asset_url(&report.out, "/static/about/index.html").unwrap();
        assert!(report.out.join(hashed.trim_start_matches('/')).exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sidecar_wins_over_data_prop() {
        let dir = make_temp();
        write_file(&dir, "data/nav.json", r#"{"from":"data"}"#);
        write_file(&dir, "pages/index.json", r#"{"nav":{"from":"sidecar"}}"#);
        write_file(&dir, "pages/index.html", "<p>{{ nav.from }}</p>");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert_eq!(output, "<p>sidecar</p>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reserved_site_name_in_sidecar_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "pages/index.json", r#"{"site":{}}"#);
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_binding_is_not_a_missing_page_prop() {
        let dir = make_temp();
        write_file(&dir, "pages/index.json", r#"{"items":["a","b"]}"#);
        write_file(
            &dir,
            "pages/index.html",
            "<p :each=\"item in items\">{{ item }}</p>",
        );

        let site = Site::load(&dir).unwrap();
        assert!(site.check().is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn out_set_to_dot_is_refused() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"out":"."}"#);
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Io(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn out_absolute_outside_root_is_refused() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        let options = BuildOptions {
            out: Some(std::env::temp_dir()),
            ..Default::default()
        };

        let err = site.build(&options).unwrap_err();
        assert!(matches!(err, SiteError::Io(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn island_assets_are_emitted_and_linked() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            "<!DOCTYPE html>\n\
             <link rel=\"insular-import\" href=\"../components/cart/cart.html\">\n\
             <html><head><title>Shop</title></head>\n\
             <body>\n\
             <cart :island=\"cart\"></cart>\n\
             </body></html>\n",
        );
        write_file(&dir, "components/cart/cart.html", "<button>Cart</button>");
        write_file(&dir, "components/cart/cart.css", "button { color: green; }");
        write_file(
            &dir,
            "components/cart/cart.js",
            "export default {\n  init: () => [{}, { tag: 'none' }],\n  update: (msg, model) => [model, { tag: 'none' }],\n  view: () => null,\n};\n",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        assert_eq!(report.islands, 1);
        assert!(report.out.join("islands/cart.view.js").exists());
        assert!(report.out.join("islands/cart.js").exists());
        assert!(report.out.join("islands/cart.css").exists());
        assert!(report.out.join("islands/runtime.js").exists());
        assert!(report.out.join("islands/vdom.js").exists());
        assert!(report.out.join("islands/expr.js").exists());
        assert!(report.out.join("islands/diffpatch.js").exists());
        assert!(report.out.join("islands/island.js").exists());

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains(r#"<link rel="stylesheet" href="/islands/cart.css">"#));
        assert!(output.contains(r#"<script type="module" src="/islands/cart.js"></script>"#));
        assert!(output.contains(r#""@insular/runtime": "/islands/runtime.js""#));
        assert!(output.contains("mountAll(document, document"));

        let view = std::fs::read_to_string(report.out.join("islands/cart.view.js")).unwrap();
        assert!(view.contains("export default function view(model, send)"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_island_component_creates_no_island_assets() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/badge.html\">\n<badge></badge>",
        );
        write_file(&dir, "components/badge.html", "<span>Badge</span>");
        write_file(&dir, "components/badge.css", "span { color: blue; }");
        write_file(&dir, "components/badge.js", "export default {};");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        assert_eq!(report.islands, 0);
        assert!(!report.out.join("islands").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unsupported_island_codegen_reports_diagnostic_and_writes_nothing() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/cart/cart.html\">\n<cart :island=\"cart\"></cart>",
        );
        // Multiple roots are unsupported by the JS view codegen.
        write_file(&dir, "components/cart/cart.html", "<p>A</p><p>B</p>");

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));
        assert!(!dir.join("dist").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn salt_bundle_is_emitted_and_linked() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            "<!DOCTYPE html><html><body>\n<button @click=\"toggle('.menu', 'open')\">Menu</button>\n</body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let usage = SaltUsage {
            actions: BTreeSet::from(["toggle".to_string()]),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };
        let bundle_name = salt_assets::bundle_name(&usage);
        assert!(report.out.join(&bundle_name).exists());

        let bundle = std::fs::read_to_string(report.out.join(&bundle_name)).unwrap();
        assert!(bundle.contains("function toggle("));
        assert!(!bundle.contains("function send("));
        assert!(bundle.contains("insular:render"));

        let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(html.contains(&bundle_name));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn salt_bridge_bundle_is_emitted_and_linked() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            r#"<!DOCTYPE html><html><body>
<button @click="get('/partials/menu.html', '#menu', 'innerHTML')">Menu</button>
</body></html>"#,
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let usage = SaltUsage {
            actions: BTreeSet::from(["get".to_string()]),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };
        let bundle_name = salt_assets::bundle_name(&usage);
        assert!(report.out.join(&bundle_name).exists());

        let bundle = std::fs::read_to_string(report.out.join(&bundle_name)).unwrap();
        assert!(bundle.contains("function get("));
        assert!(bundle.contains("function bridgeRequest("));
        assert!(!bundle.contains("function post("));

        let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(html.contains(&bundle_name));
        assert!(html.contains("data-insular-salt-click"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn salt_inside_island_emits_bundle_and_view_attribute() {
        let dir = make_temp();
        write_file(
            &dir,
            "components/counter.html",
            "<button @click=\"toggle('.counter','active')\">Toggle</button>",
        );
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/counter.html\">\n<!DOCTYPE html><html><head></head><body><counter :island=\"counter\"></counter></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let usage = SaltUsage {
            actions: BTreeSet::from(["toggle".to_string()]),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };
        let bundle_name = salt_assets::bundle_name(&usage);
        assert!(report.out.join(&bundle_name).exists());

        let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(html.contains("data-insular-salt-click"));
        assert!(html.contains(&bundle_name));

        let view = std::fs::read_to_string(report.out.join("islands/counter.view.js")).unwrap();
        assert!(view.contains("data-insular-salt-click"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn per_page_salt_bundles_are_shared_by_usage() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/toggle.html",
            "<!DOCTYPE html><html><body>\n<button @click=\"toggle('.menu', 'open')\">Menu</button>\n</body></html>",
        );
        write_file(
            &dir,
            "pages/send.html",
            "<!DOCTYPE html><html><body>\n<button @click=\"send('.menu', 'open')\">Send</button>\n</body></html>",
        );
        write_file(
            &dir,
            "pages/toggle-copy.html",
            "<!DOCTYPE html><html><body>\n<button @click=\"toggle('.menu', 'open')\">Menu</button>\n</body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let toggle_usage = SaltUsage {
            actions: BTreeSet::from(["toggle".to_string()]),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };
        let send_usage = SaltUsage {
            actions: BTreeSet::from(["send".to_string()]),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: false,
            bridge_stream: false,
        };
        let toggle_bundle = salt_assets::bundle_name(&toggle_usage);
        let send_bundle = salt_assets::bundle_name(&send_usage);

        assert_ne!(toggle_bundle, send_bundle);
        assert!(report.out.join(&toggle_bundle).exists());
        assert!(report.out.join(&send_bundle).exists());

        let toggle_html = std::fs::read_to_string(report.out.join("toggle/index.html")).unwrap();
        assert!(toggle_html.contains(&toggle_bundle));
        assert!(!toggle_html.contains(&send_bundle));

        let toggle_copy_html =
            std::fs::read_to_string(report.out.join("toggle-copy/index.html")).unwrap();
        assert!(toggle_copy_html.contains(&toggle_bundle));
        assert!(!toggle_copy_html.contains(&send_bundle));

        let send_html = std::fs::read_to_string(report.out.join("send/index.html")).unwrap();
        assert!(send_html.contains(&send_bundle));
        assert!(!send_html.contains(&toggle_bundle));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn salt_is_skipped_when_not_used() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            "<!DOCTYPE html><html><body><p>hi</p></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let entries: Vec<_> = std::fs::read_dir(&report.out)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("salt-"))
                    .unwrap_or(false)
            })
            .collect();
        assert!(entries.is_empty());

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(!output.contains("salt-"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bridge_links_emits_attribute_and_bundle() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            r#"<!DOCTYPE html><html><body>
<a href="/about" :bridge>About</a>
</body></html>"#,
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(html.contains("data-insular-bridge-link"));

        let usage = SaltUsage {
            actions: BTreeSet::new(),
            modifiers: BTreeSet::new(),
            scopes: BTreeSet::new(),
            bridge_links: true,
            bridge_stream: false,
        };
        let bundle_name = salt_assets::bundle_name(&usage);
        assert!(report.out.join(&bundle_name).exists());

        let bundle = std::fs::read_to_string(report.out.join(&bundle_name)).unwrap();
        assert!(bundle.contains("function mountBridgeLinks("));
        assert!(bundle.contains("function bridgeRequest("));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn regular_component_sibling_assets_are_linked_with_hash() {
        let dir = make_temp();
        write_file(&dir, "components/btn.html", "<button>{{ label }}</button>");
        write_file(&dir, "components/btn.css", "button { color: red; }");
        write_file(&dir, "components/btn.js", "console.log('btn');");
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/btn.html\">\n\
             <!DOCTYPE html><html><head></head><body>\n\
             <btn></btn>\n\
             <btn></btn>\n\
             </body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let css_url = hashed_asset_url(&report.out, "/components/btn.css").unwrap();
        let js_url = hashed_asset_url(&report.out, "/components/btn.js").unwrap();
        assert!(report.out.join(css_url.trim_start_matches('/')).exists());
        assert!(report.out.join(js_url.trim_start_matches('/')).exists());

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        let css_count = output.matches(&css_url).count();
        let js_count = output.matches(&js_url).count();
        assert_eq!(css_count, 1, "expected one CSS link, got {css_count}");
        assert_eq!(js_count, 1, "expected one JS script, got {js_count}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn regular_component_assets_not_linked_when_used_as_island() {
        let dir = make_temp();
        write_file(&dir, "components/counter.html", "<span>{{ count }}</span>");
        write_file(&dir, "components/counter.css", "span { color: blue; }");
        write_file(&dir, "components/counter.js", "export default {};");
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/counter.html\">\n\
             <!DOCTYPE html><html><head></head><body>\n\
             <counter :island=\"counter\"></counter>\n\
             </body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        assert!(report.out.join("islands/counter.css").exists());
        assert!(!report.out.join("components/counter.css").exists());

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains("islands/counter.css"));
        assert!(!output.contains("components/counter.css"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nested_regular_component_assets_are_linked_with_hash() {
        let dir = make_temp();
        write_file(&dir, "components/glyph.html", "<i>i</i>");
        write_file(&dir, "components/glyph.css", "i { color: green; }");
        write_file(
            &dir,
            "components/card.html",
            "<link rel=\"insular-import\" href=\"./glyph.html\"><article><glyph></glyph></article>",
        );
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/card.html\">\n\
             <!DOCTYPE html><html><head></head><body>\n\
             <card></card>\n\
             </body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let css_url = hashed_asset_url(&report.out, "/components/glyph.css").unwrap();
        assert!(report.out.join(css_url.trim_start_matches('/')).exists());

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains(&css_url));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn regular_component_typescript_sibling_is_compiled_to_js_with_hash() {
        let dir = make_temp();
        write_file(&dir, "components/btn.html", "<button>{{ label }}</button>");
        write_file(&dir, "components/btn.css", "button { color: red; }");
        write_file(
            &dir,
            "components/btn.ts",
            "const label: string = 'hello'; console.log(label);",
        );
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/btn.html\">\n\
             <!DOCTYPE html><html><head></head><body>\n\
             <btn></btn>\n\
             </body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let css_url = hashed_asset_url(&report.out, "/components/btn.css").unwrap();
        let js_url = hashed_asset_url(&report.out, "/components/btn.js").unwrap();
        assert!(report.out.join(css_url.trim_start_matches('/')).exists());
        assert!(report.out.join(js_url.trim_start_matches('/')).exists());
        assert!(!report.out.join("components/btn.ts").exists());

        let js = std::fs::read_to_string(report.out.join(js_url.trim_start_matches('/'))).unwrap();
        assert!(js.contains("const label = \"hello\""));
        assert!(!js.contains(": string"));

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains(&format!(r#"src="{js_url}""#)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn island_typescript_sibling_is_compiled_to_js() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            "<!DOCTYPE html>\n\
             <link rel=\"insular-import\" href=\"../components/cart/cart.html\">\n\
             <html><head><title>Shop</title></head>\n\
             <body>\n\
             <cart :island=\"cart\"></cart>\n\
             </body></html>\n",
        );
        write_file(&dir, "components/cart/cart.html", "<button>Cart</button>");
        write_file(&dir, "components/cart/cart.css", "button { color: green; }");
        write_file(
            &dir,
            "components/cart/cart.ts",
            "export default {\n\
             init: (): [Record<string, unknown>, { tag: 'none' }] => [{}, { tag: 'none' }],\n\
             update: (msg: string, model: Record<string, unknown>): [Record<string, unknown>, { tag: 'none' }] => [model, { tag: 'none' }],\n\
             view: () => null,\n\
             };\n",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        assert!(report.out.join("islands/cart.js").exists());
        assert!(!report.out.join("islands/cart.ts").exists());

        let js = std::fs::read_to_string(report.out.join("islands/cart.js")).unwrap();
        assert!(!js.contains(": Record<string, unknown>"));
        assert!(js.contains("export default"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nested_flat_component_assets_preserve_path_with_hash() {
        let dir = make_temp();
        write_file(
            &dir,
            "components/about/team.html",
            "<span>{{ name }}</span>",
        );
        write_file(&dir, "components/about/team.css", "span { color: red; }");
        write_file(&dir, "components/about/team.js", "console.log('team');");
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/about/team.html\">\n\
             <!DOCTYPE html><html><head></head><body>
\
             <team></team>
\
             </body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let css_url = hashed_asset_url(&report.out, "/components/about/team.css").unwrap();
        let js_url = hashed_asset_url(&report.out, "/components/about/team.js").unwrap();
        assert!(report.out.join(css_url.trim_start_matches('/')).exists());
        assert!(report.out.join(js_url.trim_start_matches('/')).exists());

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        let css_count = output.matches(&css_url).count();
        let js_count = output.matches(&js_url).count();
        assert_eq!(css_count, 1, "expected one CSS link, got {css_count}");
        assert_eq!(js_count, 1, "expected one JS script, got {js_count}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nested_directory_component_assets_preserve_path_with_hash() {
        let dir = make_temp();
        write_file(
            &dir,
            "components/feedback/alert/alert.html",
            "<div>{{ message }}</div>",
        );
        write_file(
            &dir,
            "components/feedback/alert/alert.css",
            "div { color: blue; }",
        );
        write_file(
            &dir,
            "components/feedback/alert/alert.js",
            "console.log('alert');",
        );
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/feedback/alert/alert.html\">\n\
             <!DOCTYPE html><html><head></head><body>
\
             <alert></alert>
\
             </body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let css_url =
            hashed_asset_url(&report.out, "/components/feedback/alert/alert.css").unwrap();
        let js_url = hashed_asset_url(&report.out, "/components/feedback/alert/alert.js").unwrap();
        assert!(report.out.join(css_url.trim_start_matches('/')).exists());
        assert!(report.out.join(js_url.trim_start_matches('/')).exists());

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        let css_count = output.matches(&css_url).count();
        let js_count = output.matches(&js_url).count();
        assert_eq!(css_count, 1, "expected one CSS link, got {css_count}");
        assert_eq!(js_count, 1, "expected one JS script, got {js_count}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn aliased_nested_component_assets_preserve_path() {
        let dir = make_temp();
        write_file(
            &dir,
            "components/about/team.html",
            "<span>{{ name }}</span>",
        );
        write_file(&dir, "components/about/team.css", "span { color: red; }");
        write_file(&dir, "components/home/team.html", "<span>{{ name }}</span>");
        write_file(&dir, "components/home/team.css", "span { color: blue; }");
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/about/team.html\" as=\"about-team\">\n\
             <link rel=\"insular-import\" href=\"../components/home/team.html\" as=\"home-team\">\n\
             <!DOCTYPE html><html><head></head><body>
\
             <about-team></about-team>
\
             <home-team></home-team>
\
             </body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let about_css = hashed_asset_url(&report.out, "/components/about/team.css").unwrap();
        let home_css = hashed_asset_url(&report.out, "/components/home/team.css").unwrap();
        assert!(report.out.join(about_css.trim_start_matches('/')).exists());
        assert!(report.out.join(home_css.trim_start_matches('/')).exists());

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains(&about_css));
        assert!(output.contains(&home_css));
        assert!(!output.contains("/components/team.css"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn global_alias_imports_nested_component() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"aliases": {"shadcn-button": "components/shadcn/button"}}"#,
        );
        write_file(
            &dir,
            "components/shadcn/button/button.html",
            "<button>{{ label }}</button>",
        );
        write_file(
            &dir,
            "components/shadcn/button/button.css",
            "button { color: red; }",
        );
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"shadcn-button\">\n\
             <!DOCTYPE html><html><head></head><body>
\
             <shadcn-button label=\"Click\"></shadcn-button>
\
             </body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let css_url =
            hashed_asset_url(&report.out, "/components/shadcn/button/button.css").unwrap();
        assert!(report.out.join(css_url.trim_start_matches('/')).exists());

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains(&css_url));
        assert!(output.contains("<button data-insular-component=\"shadcn-button\">Click</button>"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dynamic_route_generates_pages() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/blog/[slug].html",
            "<h1>{{ title }}</h1><p>{{ slug }}</p><a href=\"{{ page.url }}\">link</a>",
        );
        write_file(
            &dir,
            "pages/blog/[slug].json",
            r#"[
                { "params": { "slug": "hello" }, "props": { "title": "Hello" } },
                { "params": { "slug": "world" }, "props": { "title": "World" } }
            ]"#,
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        assert!(report.out.join("blog/hello/index.html").exists());
        assert!(report.out.join("blog/world/index.html").exists());

        let hello = std::fs::read_to_string(report.out.join("blog/hello/index.html")).unwrap();
        assert_eq!(
            hello,
            "<h1>Hello</h1><p>hello</p><a href=\"/blog/hello/\">link</a>"
        );

        let world = std::fs::read_to_string(report.out.join("blog/world/index.html")).unwrap();
        assert_eq!(
            world,
            "<h1>World</h1><p>world</p><a href=\"/blog/world/\">link</a>"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dynamic_route_missing_sidecar_is_error() {
        let dir = make_temp();
        write_file(&dir, "pages/blog/[slug].html", "<p>{{ slug }}</p>");

        let err = match Site::load(&dir) {
            Err(err) => err,
            Ok(_) => panic!("expected error"),
        };
        assert!(matches!(err, SiteError::Index(_)));
        assert!(err.to_string().contains("sidecar"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dynamic_route_missing_param_is_error() {
        let dir = make_temp();
        write_file(&dir, "pages/blog/[slug].html", "<p>{{ slug }}</p>");
        write_file(
            &dir,
            "pages/blog/[slug].json",
            r#"[{ "params": {}, "props": {} }]"#,
        );

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));
        assert!(err.to_string().contains("slug"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dynamic_route_duplicate_param_is_error() {
        let dir = make_temp();
        write_file(&dir, "pages/blog/[slug].html", "<p>{{ slug }}</p>");
        write_file(
            &dir,
            "pages/blog/[slug].json",
            r#"[
                { "params": { "slug": "hello" } },
                { "params": { "slug": "hello" } }
            ]"#,
        );

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));
        assert!(err.to_string().contains("hello"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dynamic_route_collides_with_static_page() {
        let dir = make_temp();
        write_file(&dir, "pages/blog/[slug].html", "<p>{{ slug }}</p>");
        write_file(
            &dir,
            "pages/blog/[slug].json",
            r#"[{ "params": { "slug": "about" } }]"#,
        );
        write_file(&dir, "pages/blog/about.html", "<p>Static</p>");

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dynamic_route_invalid_slug_value_is_error() {
        let dir = make_temp();
        write_file(&dir, "pages/blog/[slug].html", "<p>{{ slug }}</p>");
        write_file(
            &dir,
            "pages/blog/[slug].json",
            r#"[{ "params": { "slug": "a/b" } }]"#,
        );

        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(matches!(err, SiteError::Diagnostics(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn collection_records_are_available_in_templates() {
        let dir = make_temp();
        write_file(
            &dir,
            "collections/blog/hello-world.json",
            r#"{"title":"Hello"}"#,
        );
        write_file(
            &dir,
            "pages/index.html",
            "<p>{{ collections.blog[0].title }}</p>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert_eq!(output, "<p>Hello</p>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn collection_records_are_sorted_by_filename() {
        let dir = make_temp();
        write_file(&dir, "collections/blog/b.json", r#"{"title":"B"}"#);
        write_file(&dir, "collections/blog/a.json", r#"{"title":"A"}"#);
        write_file(
            &dir,
            "pages/index.html",
            "<p>{{ collections.blog[0].title }}</p><p>{{ collections.blog[1].title }}</p>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert_eq!(output, "<p>A</p><p>B</p>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn collection_record_array_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "collections/blog/post.json", r#"[]"#);
        write_file(
            &dir,
            "pages/index.html",
            "<p>{{ collections.blog[0].title }}</p>",
        );

        let err = match Site::load(&dir) {
            Err(err) => err,
            Ok(_) => panic!("expected error"),
        };
        assert!(matches!(err, SiteError::Diagnostics(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_and_collection_with_same_name_are_independent() {
        let dir = make_temp();
        write_file(&dir, "data/nav.json", r#"{"from":"data"}"#);
        write_file(
            &dir,
            "collections/nav/item.json",
            r#"{"from":"collection"}"#,
        );
        write_file(
            &dir,
            "pages/index.html",
            "<p>{{ nav.from }}</p><p>{{ collections.nav[0].from }}</p>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert_eq!(output, "<p>data</p><p>collection</p>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sitemap_and_robots_are_generated_from_site_url() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"site": {"url": "https://example.com"}}"#,
        );
        write_file(&dir, "pages/about.html", "<p>About</p>");
        write_file(&dir, "pages/blog/hello.html", "<p>Hello</p>");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let sitemap = std::fs::read_to_string(report.out.join("sitemap.xml")).unwrap();
        assert!(sitemap.contains("https://example.com/about/"));
        assert!(sitemap.contains("https://example.com/blog/hello/"));
        assert!(sitemap.starts_with("<?xml"));

        let robots = std::fs::read_to_string(report.out.join("robots.txt")).unwrap();
        assert!(robots.contains("Sitemap: https://example.com/sitemap.xml"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sitemap_excludes_patterns_and_adds_disallow_to_robots() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"site": {"url": "https://example.com", "sitemap": {"exclude": ["/drafts/*"]}}}"#,
        );
        write_file(&dir, "pages/about.html", "<p>About</p>");
        write_file(&dir, "pages/drafts/secret.html", "<p>Secret</p>");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let sitemap = std::fs::read_to_string(report.out.join("sitemap.xml")).unwrap();
        assert!(sitemap.contains("https://example.com/about/"));
        assert!(!sitemap.contains("https://example.com/drafts/secret/"));

        let robots = std::fs::read_to_string(report.out.join("robots.txt")).unwrap();
        assert!(robots.contains("Disallow: /drafts/"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_site_url_skips_sitemap_and_robots() {
        let dir = make_temp();
        write_file(&dir, "pages/about.html", "<p>About</p>");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        assert!(!report.out.join("sitemap.xml").exists());
        assert!(!report.out.join("robots.txt").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_builds_produce_identical_sitemaps() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"site": {"url": "https://example.com"}}"#,
        );
        write_file(&dir, "pages/about.html", "<p>About</p>");
        write_file(&dir, "pages/blog/hello.html", "<p>Hello</p>");

        let site = Site::load(&dir).unwrap();
        site.build(&BuildOptions::default()).unwrap();
        let first = std::fs::read_to_string(dir.join("dist/sitemap.xml")).unwrap();

        site.build(&BuildOptions::default()).unwrap();
        let second = std::fs::read_to_string(dir.join("dist/sitemap.xml")).unwrap();

        assert_eq!(first, second);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn static_helper_rewrites_to_hashed_url() {
        let dir = make_temp();
        write_file(&dir, "static/logo.png", "PNG");
        write_file(
            &dir,
            "pages/index.html",
            "<img src=\"{{ static('logo.png') }}\">",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let hashed = hashed_asset_url(&report.out, "/static/logo.png").unwrap();
        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains(&format!(r#"src="{hashed}""#)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn asset_helper_rewrites_to_hashed_image_url() {
        let dir = make_temp();
        write_rgb_jpeg(&dir, "assets/images/hero.jpg", 100, 50);
        write_file(
            &dir,
            "pages/index.html",
            "<img src=\"{{ asset('images/hero.jpg') }}\">",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let hashed = hashed_asset_url(&report.out, "/static/images/hero.jpg").unwrap();
        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains(&format!(r#"src="{hashed}""#)));
        assert!(report.out.join(hashed.trim_start_matches('/')).exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn image_config_generates_width_and_format_variants() {
        let dir = make_temp();
        write_rgb_jpeg(&dir, "assets/images/hero.jpg", 100, 50);
        write_file(
            &dir,
            "insular.json",
            r#"{"images": {"widths": [50], "formats": ["webp"]}}"#,
        );
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let original = hashed_asset_url(&report.out, "/static/images/hero.jpg").unwrap();
        let resized = hashed_asset_url(&report.out, "/static/images/hero.50.jpg").unwrap();
        let webp = hashed_asset_url(&report.out, "/static/images/hero.50.webp").unwrap();

        assert!(report.out.join(original.trim_start_matches('/')).exists());
        assert!(report.out.join(resized.trim_start_matches('/')).exists());
        assert!(report.out.join(webp.trim_start_matches('/')).exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn components_helper_rewrites_to_hashed_url() {
        let dir = make_temp();
        write_file(&dir, "components/btn.html", "<button>OK</button>");
        write_file(&dir, "components/btn.css", "button { color: red; }");
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/btn.html\">\n\
             <link rel=\"stylesheet\" href=\"{{ components('btn.css') }}\">\n\
             <btn></btn>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let hashed = hashed_asset_url(&report.out, "/components/btn.css").unwrap();
        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains(&format!(r#"href="{hashed}""#)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn root_helper_resolves_page_url() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            "<a href=\"{{ root('about') }}\">About</a>",
        );
        write_file(&dir, "pages/about.html", "<p>About</p>");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(output.contains(r#"href="/about/""#));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn assets_json_maps_logical_to_hashed_urls() {
        let dir = make_temp();
        write_file(&dir, "static/app.css", "body{}");
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        assert!(report.out.join("assets.json").exists());
        let content = std::fs::read_to_string(report.out.join("assets.json")).unwrap();
        assert!(content.contains("\"/static/app.css\""));
        assert!(content.contains("\"/static/app."));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_static_asset_is_reported_by_check() {
        let dir = make_temp();
        write_file(
            &dir,
            "pages/index.html",
            "<img src=\"{{ static('missing.png') }}\">",
        );

        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();
        let messages: Vec<String> = diagnostics.into_iter().map(|d| d.message).collect();
        assert!(
            messages
                .iter()
                .any(|m| m.contains("missing asset `static('missing.png')`"))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_component_asset_is_reported_by_check() {
        let dir = make_temp();
        write_file(&dir, "components/btn.html", "<button>OK</button>");
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/btn.html\">\n\
             <link rel=\"stylesheet\" href=\"{{ components('btn.css') }}\">",
        );

        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();
        let messages: Vec<String> = diagnostics.into_iter().map(|d| d.message).collect();
        assert!(
            messages
                .iter()
                .any(|m| m.contains("missing asset `components('btn.css')`"))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_page_renders_with_frontmatter_and_body() {
        let dir = make_temp();
        write_file(
            &dir,
            "content/blog/hello.md",
            "---\ntitle: Hello\n---\n\n# Hello\n",
        );
        write_file(
            &dir,
            "pages/index.html",
            "<p>{{ collections.blog[0].title }}</p>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let html = std::fs::read_to_string(report.out.join("blog/hello/index.html")).unwrap();
        assert!(html.contains("<h1>Hello</h1>"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_page_uses_layout_and_content_slot() {
        let dir = make_temp();
        write_file(
            &dir,
            "content/about.md",
            "---\nlayout: base\n---\n\nAbout us\n",
        );
        write_file(
            &dir,
            "layouts/base.html",
            "<html><body><slot></slot></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let html = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
        assert!(html.contains("<p>About us</p>"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_relative_asset_url_is_rewritten() {
        let dir = make_temp();
        write_file(&dir, "static/img/hero.jpg", "bytes");
        write_file(&dir, "content/post.md", "# Post\n\n![Alt](img/hero.jpg)\n");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();
        let hashed = hashed_asset_url(&report.out, "/static/img/hero.jpg").unwrap();
        assert!(html.contains(&hashed));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_static_helper_url_is_rewritten() {
        let dir = make_temp();
        write_file(&dir, "static/img/hero.jpg", "bytes");
        write_file(
            &dir,
            "content/post.md",
            "# Post\n\n![Alt](static('img/hero.jpg'))\n",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();
        let hashed = hashed_asset_url(&report.out, "/static/img/hero.jpg").unwrap();
        assert!(html.contains(&hashed));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_markdown_asset_is_reported_by_check() {
        let dir = make_temp();
        write_file(
            &dir,
            "content/post.md",
            "# Post\n\n![Alt](img/missing.jpg)\n",
        );

        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();
        let messages: Vec<String> = diagnostics.into_iter().map(|d| d.message).collect();
        assert!(messages.iter().any(|m| m.contains("missing static asset")));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_output_emits_companion_for_markdown_and_html_pages() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"markdown_output":true}"#);
        write_file(
            &dir,
            "content/blog/hello.md",
            "---\ntitle: Hello\n---\n\n# Hello\n",
        );
        write_file(&dir, "pages/about.html", "<h1>About</h1>");

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let md = std::fs::read_to_string(report.out.join("blog/hello/index.md")).unwrap();
        assert_eq!(md.trim(), "# Hello");

        let html_md = std::fs::read_to_string(report.out.join("about/index.md")).unwrap();
        assert!(html_md.contains("# About"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn content_subdirectory_becomes_collection() {
        let dir = make_temp();
        write_file(
            &dir,
            "content/blog/first.md",
            "---\ntitle: First\n---\n\nFirst post\n",
        );
        write_file(
            &dir,
            "content/blog/second.md",
            "---\ntitle: Second\n---\n\nSecond post\n",
        );
        write_file(
            &dir,
            "pages/index.html",
            "<p>{{ collections.blog[0].title }}</p><p>{{ collections.blog[1].title }}</p>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert_eq!(output, "<p>First</p><p>Second</p>");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn content_hashes_are_byte_reproducible() {
        let dir = make_temp();
        write_file(&dir, "static/app.css", "body{}");
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        site.build(&BuildOptions::default()).unwrap();
        let first = std::fs::read_to_string(dir.join("dist/assets.json")).unwrap();

        site.build(&BuildOptions::default()).unwrap();
        let second = std::fs::read_to_string(dir.join("dist/assets.json")).unwrap();

        assert_eq!(first, second);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn css_validation_reports_syntax_errors_when_enabled() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"css": {"validate": true}, "theme": ["themes/acme.css"]}"#,
        );
        write_file(&dir, "themes/acme.css", ".btn { color: red; }");
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        write_file(&dir, "themes/acme.css", ".btn { color; }");
        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].message.contains("CSS syntax error"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn css_validation_is_opt_in() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"theme": ["themes/acme.css"]}"#);
        write_file(&dir, "themes/acme.css", ".btn { color; }");
        write_file(&dir, "pages/index.html", "<p>Home</p>");

        let site = Site::load(&dir).unwrap();
        let diagnostics = site.check();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn design_tokens_generate_css_file_and_link() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"css": {"tokens": {"brand": "rebeccapurple", "radius": "0.5rem"}}}"#,
        );
        write_file(
            &dir,
            "pages/index.html",
            "<html><head></head><body><p>Home</p></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let tokens = std::fs::read_to_string(report.out.join("insular-tokens.css")).unwrap();
        assert!(tokens.contains("--brand: rebeccapurple;"));
        assert!(tokens.contains("--radius: 0.5rem;"));

        let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(html.contains(r#"<link rel="stylesheet" href="/insular-tokens.css">"#));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn design_md_generates_token_css_with_typography() {
        let dir = make_temp();
        write_file(
            &dir,
            "DESIGN.md",
            r#"---
colors:
  primary: '#1A1C2E'
typography:
  body-md:
    fontFamily: 'Public Sans'
    fontSize: 1rem
---
# Design system
"#,
        );
        write_file(
            &dir,
            "pages/index.html",
            "<html><head></head><body><p>Home</p></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let tokens = std::fs::read_to_string(report.out.join("insular-tokens.css")).unwrap();
        assert!(tokens.contains("--color-primary: #1A1C2E;"));
        assert!(tokens.contains("--typography-body-md-font-family:"));
        assert!(tokens.contains("--typography-body-md-font-size: 1rem;"));
        assert!(tokens.contains("--typography-body-md-font-weight: 400;"));

        let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(html.contains(r#"<link rel="stylesheet" href="/insular-tokens.css">"#));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn design_md_and_css_tokens_layer() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"css": {"tokens": {"brand": "rebeccapurple"}}}"#,
        );
        write_file(
            &dir,
            "DESIGN.md",
            r#"---
colors:
  primary: '#1A1C2E'
---
# Design system
"#,
        );
        write_file(
            &dir,
            "pages/index.html",
            "<html><head></head><body><p>Home</p></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let tokens = std::fs::read_to_string(report.out.join("insular-tokens.css")).unwrap();
        let design_offset = tokens.find("--color-primary: #1A1C2E;").unwrap();
        let css_tokens_offset = tokens.find("--brand: rebeccapurple;").unwrap();
        assert!(
            css_tokens_offset < design_offset,
            "css.tokens should come before DESIGN.md tokens so DESIGN.md wins"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn design_md_config_path_overrides_default() {
        let dir = make_temp();
        write_file(
            &dir,
            "insular.json",
            r#"{"design": {"system": "brand/DESIGN.md"}}"#,
        );
        write_file(
            &dir,
            "brand/DESIGN.md",
            r#"---
colors:
  brand: '#BADA55'
---
# Brand design
"#,
        );
        write_file(
            &dir,
            "DESIGN.md",
            r#"---
colors:
  brand: '#DEADBEEF'
---
# Default design
"#,
        );
        write_file(
            &dir,
            "pages/index.html",
            "<html><head></head><body><p>Home</p></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let tokens = std::fs::read_to_string(report.out.join("insular-tokens.css")).unwrap();
        assert!(tokens.contains("--color-brand: #BADA55;"));
        assert!(!tokens.contains("#DEADBEEF"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_design_md_reports_diagnostic() {
        let dir = make_temp();
        write_file(
            &dir,
            "DESIGN.md",
            r#"---
typography:
  body-md: not-a-mapping
---
# Design system
"#,
        );
        write_file(
            &dir,
            "pages/index.html",
            "<html><head></head><body><p>Home</p></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let result = site.build(&BuildOptions::default());
        let err = result.expect_err("build should fail with invalid DESIGN.md");
        let msg = format!("{err}");
        assert!(msg.contains("DESIGN.md"), "{msg}");
        assert!(msg.contains("typography"), "{msg}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rewrites_static_urls_in_theme_css() {
        let dir = make_temp();
        write_file(&dir, "insular.json", r#"{"theme": ["themes/acme.css"]}"#);
        write_file(&dir, "static/img/logo.png", "PNG");
        write_file(
            &dir,
            "themes/acme.css",
            ".hero { background: url('/static/img/logo.png'); }",
        );
        write_file(
            &dir,
            "pages/index.html",
            "<html><head></head><body><p>Home</p></body></html>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let css = std::fs::read_to_string(report.out.join("themes/acme.css")).unwrap();
        assert!(!css.contains("/static/img/logo.png"));
        assert!(css.contains("/static/img/logo."));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rewrites_component_asset_urls_in_component_css() {
        let dir = make_temp();
        write_file(
            &dir,
            "components/card/card.html",
            "<article class=\"card\"><slot></slot></article>",
        );
        write_file(
            &dir,
            "components/card/card.css",
            ".icon { background: url('/components/card/icon.svg'); }",
        );
        write_file(&dir, "components/card/icon.svg", "<svg></svg>");
        write_file(
            &dir,
            "pages/index.html",
            "<link rel=\"insular-import\" href=\"../components/card/card.html\"><card></card>",
        );

        let site = Site::load(&dir).unwrap();
        let report = site.build(&BuildOptions::default()).unwrap();

        let icon_url =
            hashed_asset_url(&report.out, "/components/card/icon.svg").expect("hashed icon exists");
        let css_url = hashed_asset_url(&report.out, "/components/card/card.css")
            .expect("hashed card css exists");

        let css = std::fs::read_to_string(report.out.join(&css_url[1..])).unwrap();
        assert!(css.contains(&format!("url({icon_url})")));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
