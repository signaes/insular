//! Page rendering pipeline.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::template::ast::ComponentDef;
use insular_core::{Diagnostic, Slots, Template, Value};

use crate::site::component_assets;
use crate::site::config::PropCheck;
use crate::site::index::PageEntry;
use crate::site::markdown::{self, ParsedMarkdown};
use crate::site::props as prop_ops;

/// Source type for a render task.
#[derive(Debug, Clone, PartialEq)]
pub enum RenderSource {
    /// A `.html` page or dynamic route template.
    Html,

    /// A `.md` content page; the template path points to the markdown source.
    Markdown,
}

/// A concrete page to render, produced from either a static page, a dynamic
/// route sidecar entry, or a markdown content page.
pub struct RenderTask {
    /// Logical path used for `page.url`, `page.path`, and output path
    /// computation. For dynamic routes this has parameter placeholders
    /// replaced with actual values.
    pub logical_path: PathBuf,

    /// Source path to the template. For HTML pages this is the `.html` file;
    /// for dynamic routes it is the `[param].html` template; for markdown it
    /// is the `.md` source file.
    pub template_path: PathBuf,

    /// Synthetic sidecar object for this render, or `None` for a page without
    /// a sidecar.
    pub sidecar: Option<String>,

    /// Whether the source is HTML or Markdown.
    pub source: RenderSource,
}

/// A rendered page ready for asset injection and writing.
pub struct RenderedPage {
    /// Output path relative to the build output directory.
    pub output_path: PathBuf,

    /// Final HTML string (before asset injection).
    pub html: String,

    /// Rendered `mrk::Node` tree used for island and salt discovery.
    pub nodes: Vec<mrk::Node>,

    /// Island component definitions referenced by this page.
    pub island_defs: BTreeMap<String, Rc<ComponentDef>>,

    /// Regular component definitions referenced by this page.
    pub regular_defs: BTreeMap<String, Rc<ComponentDef>>,

    /// Original markdown body for `.md` sources, or a best-effort markdown
    /// rendering for `.html` sources. Only set when `markdown_output` is true.
    pub markdown_body: Option<String>,
}

/// Render every task into a page output and collect diagnostics.
pub fn render_pages(
    site: &crate::site::Site,
    tasks: &[RenderTask],
    asset_functions: &crate::site::assets::AssetFunctions,
) -> (Vec<RenderedPage>, Vec<Diagnostic>) {
    let ctx = insular_core::template::render::Context {
        functions: asset_functions,
    };

    let mut pages = Vec::with_capacity(tasks.len());
    let mut diagnostics = Vec::new();

    for task in tasks {
        asset_functions.clear_missing();

        let (page, mut page_diagnostics) = match task.source {
            RenderSource::Html => render_html_page(site, task, &ctx, asset_functions),
            RenderSource::Markdown => render_markdown_page(site, task, &ctx, asset_functions),
        };

        diagnostics.append(&mut page_diagnostics);
        if let Some(page) = page {
            pages.push(page);
        }
    }

    (pages, diagnostics)
}

fn render_html_page(
    site: &crate::site::Site,
    task: &RenderTask,
    ctx: &insular_core::template::render::Context,
    asset_functions: &crate::site::assets::AssetFunctions,
) -> (Option<RenderedPage>, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();

    let entry = PageEntry {
        html_path: site.root().join(&task.template_path),
        sidecar: task.sidecar.clone(),
    };

    let sidecar_value = match site.parse_sidecar_layout(&task.logical_path, &entry) {
        Ok(value) => value,
        Err(err) => return (None, vec![err]),
    };

    let props = match site.page_props(&task.logical_path, &entry, &sidecar_value) {
        Ok(props) => props,
        Err(err) => {
            return (
                None,
                vec![site.prop_error_diagnostic(&task.logical_path, err)],
            );
        }
    };

    let page_source = match site.read_file(&site.root().join(&task.template_path)) {
        Ok(source) => source,
        Err(err) => return (None, vec![err]),
    };

    let page_origin = site.root().join(&task.template_path);
    let page_analysis =
        match Template::parse_page_with_aliases(&page_source, &page_origin, &site.config().aliases)
        {
            Ok(analysis) => analysis,
            Err(err) => {
                diagnostics.extend(
                    err.diagnostics
                        .into_iter()
                        .map(|d| site.strip_root_diagnostic(d)),
                );
                return (None, diagnostics);
            }
        };

    if site.config().prop_check == PropCheck::Strict {
        diagnostics.extend(prop_ops::check(
            &page_analysis.template,
            &props,
            &task.logical_path,
        ));
    }

    let (mut page_island_defs, mut page_regular_defs) =
        component_assets::collect_component_defs(page_analysis.template.analyzed());

    let layout_name = select_layout(&sidecar_value, site.config().layout.as_ref());

    if layout_name.is_none() && !page_analysis.named_slots.is_empty() {
        diagnostics.push(Diagnostic::new(
            &task.logical_path,
            1,
            1,
            "page has top-level `<template slot=\"...\">` but no layout is selected",
        ));
    }

    let (html, nodes) = if let Some(name) = layout_name {
        if is_full_document(&page_analysis.template) {
            diagnostics.push(Diagnostic::new(
                &task.logical_path,
                1,
                1,
                "full-document pages cannot use a layout",
            ));
        }

        let layout_path = site.root().join("layouts").join(format!("{name}.html"));
        let layout_relative = site.strip_root(&layout_path);
        let layout = match Template::parse_file_with_aliases(&layout_path, &site.config().aliases) {
            Ok(layout) => {
                let (layout_island_defs, layout_regular_defs) =
                    component_assets::collect_component_defs(layout.analyzed());
                page_island_defs.extend(layout_island_defs);
                page_regular_defs.extend(layout_regular_defs);
                layout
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
                        .map(|d| site.strip_root_diagnostic(d)),
                );
                return (None, diagnostics);
            }
        };

        if site.config().prop_check == PropCheck::Strict {
            diagnostics.extend(prop_ops::check(&layout, &props, &layout_relative));
        }

        let body = page_analysis
            .template
            .nodes_with_context(&props, &Slots::default(), ctx);
        let mut named = BTreeMap::new();

        for name in page_analysis.named_slots.keys() {
            named.insert(
                name.clone(),
                page_analysis.named_slot_nodes_with_context(name, &props, ctx),
            );
        }

        let slots = Slots {
            default: body,
            named,
        };
        let nodes = layout.nodes_with_context(&props, &slots, ctx);
        (crate::render_nodes(&nodes), nodes)
    } else {
        let nodes = page_analysis
            .template
            .nodes_with_context(&props, &Slots::default(), ctx);
        (crate::render_nodes(&nodes), nodes)
    };

    diagnostics.extend(collect_missing_assets(asset_functions, &task.logical_path));

    let markdown_body = Some(markdown::mrk_nodes_to_markdown(&nodes));

    let page = RenderedPage {
        output_path: crate::site::build::output_path_for_page(
            &task.logical_path,
            site.config().url_style,
        ),
        html,
        nodes,
        island_defs: page_island_defs,
        regular_defs: page_regular_defs,
        markdown_body,
    };

    (Some(page), diagnostics)
}

fn render_markdown_page(
    site: &crate::site::Site,
    task: &RenderTask,
    ctx: &insular_core::template::render::Context,
    asset_functions: &crate::site::assets::AssetFunctions,
) -> (Option<RenderedPage>, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();

    let md_path = site.root().join(&task.template_path);
    let md_source = match site.read_file(&md_path) {
        Ok(source) => source,
        Err(err) => return (None, vec![err]),
    };

    let parsed = match markdown::parse(&md_source, &md_path) {
        Ok(parsed) => parsed,
        Err(err) => return (None, vec![err]),
    };

    let sidecar_value =
        match site.parse_sidecar_layout_from_source(&task.logical_path, task.sidecar.as_deref()) {
            Ok(value) => value,
            Err(err) => return (None, vec![err]),
        };

    let props = match site.markdown_props(&task.logical_path, &parsed, &sidecar_value) {
        Ok(props) => props,
        Err(err) => {
            return (
                None,
                vec![site.prop_error_diagnostic(&task.logical_path, err)],
            );
        }
    };

    let body_markdown = markdown::rewrite_urls(&parsed.body_markdown, |url| {
        asset_functions.rewrite_markdown_url(url, &props)
    });
    let body_html = markdown::markdown_to_html(&body_markdown);

    let layout_name = match select_markdown_layout(
        &parsed,
        &sidecar_value,
        site.config().layout.as_ref(),
        &md_path,
    ) {
        Ok(name) => name,
        Err(err) => return (None, vec![err]),
    };

    let (html, nodes, island_defs, regular_defs) = if let Some(name) = layout_name {
        let layout_path = site.root().join("layouts").join(format!("{name}.html"));
        let layout_relative = site.strip_root(&layout_path);
        let layout = match Template::parse_file_with_aliases(&layout_path, &site.config().aliases) {
            Ok(layout) => layout,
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
                        .map(|d| site.strip_root_diagnostic(d)),
                );
                return (None, diagnostics);
            }
        };

        let (layout_island_defs, layout_regular_defs) =
            component_assets::collect_component_defs(layout.analyzed());

        if site.config().prop_check == PropCheck::Strict {
            diagnostics.extend(prop_ops::check(&layout, &props, &layout_relative));
        }

        let body_nodes = match parse_markdown_body(&body_html, &task.logical_path) {
            Ok(nodes) => nodes,
            Err(err) => return (None, vec![err]),
        };

        let slots = Slots {
            default: body_nodes,
            named: BTreeMap::new(),
        };
        let nodes = layout.nodes_with_context(&props, &slots, ctx);
        (
            crate::render_nodes(&nodes),
            nodes,
            layout_island_defs,
            layout_regular_defs,
        )
    } else {
        let nodes = match parse_markdown_body(&body_html, &task.logical_path) {
            Ok(nodes) => nodes,
            Err(err) => return (None, vec![err]),
        };
        (body_html.clone(), nodes, BTreeMap::new(), BTreeMap::new())
    };

    diagnostics.extend(collect_missing_assets(asset_functions, &task.logical_path));

    let page = RenderedPage {
        output_path: crate::site::build::output_path_for_page(
            &task.logical_path,
            site.config().url_style,
        ),
        html,
        nodes,
        island_defs,
        regular_defs,
        markdown_body: Some(parsed.body_markdown.clone()),
    };

    (Some(page), diagnostics)
}

fn select_layout<'a>(
    sidecar_value: &'a crate::site::build::SidecarValue,
    config_layout: Option<&'a String>,
) -> Option<&'a String> {
    match sidecar_value.layout.as_ref() {
        Some(Some(name)) => Some(name),
        Some(None) => None,
        None => config_layout,
    }
}

pub(crate) fn select_markdown_layout(
    parsed: &ParsedMarkdown,
    sidecar_value: &crate::site::build::SidecarValue,
    config_layout: Option<&String>,
    md_path: &Path,
) -> Result<Option<String>, Diagnostic> {
    let sidecar_layout = sidecar_value.layout.clone();

    let frontmatter_layout = match parsed.frontmatter.get("layout") {
        Some(Value::Null) => Some(None),
        Some(Value::Str(name)) => Some(Some(name.to_string())),
        Some(_) => {
            return Err(Diagnostic::new(
                md_path,
                1,
                1,
                "frontmatter `layout` must be a string or null",
            ));
        }
        None => None,
    };

    let chosen = match (sidecar_layout, frontmatter_layout) {
        (Some(layout), _) => layout,
        (None, Some(layout)) => layout,
        (None, None) => config_layout.cloned(),
    };

    Ok(chosen)
}

fn parse_markdown_body(body_html: &str, logical_path: &Path) -> Result<Vec<mrk::Node>, Diagnostic> {
    let parsed = mrk_html::parse_fragment(body_html).map_err(|err| {
        Diagnostic::new(logical_path, 1, 1, format!("markdown HTML error: {err}"))
    })?;
    Ok(parsed.iter().map(mrk_html::to_mrk).collect())
}

fn collect_missing_assets(
    asset_functions: &crate::site::assets::AssetFunctions,
    logical_path: &Path,
) -> Vec<Diagnostic> {
    asset_functions
        .take_missing()
        .into_iter()
        .map(|missing| {
            Diagnostic::new(
                logical_path,
                1,
                1,
                format!("missing static asset `{missing}`"),
            )
        })
        .collect()
}

fn is_full_document(template: &Template) -> bool {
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
