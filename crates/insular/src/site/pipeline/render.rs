//! Page rendering pipeline.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use insular_core::template::ast::ComponentDef;
use insular_core::{Diagnostic, Slots, Template};

use crate::site::component_assets;
use crate::site::config::PropCheck;
use crate::site::index::PageEntry;
use crate::site::props as prop_ops;

/// A concrete page to render, produced from either a static page or a
/// single entry in a dynamic route sidecar.
pub struct RenderTask {
    /// Logical path used for `page.url`, `page.path`, and output path
    /// computation. For dynamic routes this has parameter placeholders
    /// replaced with actual values.
    pub logical_path: PathBuf,

    /// Source path to the `.html` template. For dynamic routes this is the
    /// `[param].html` template, not the substituted logical path.
    pub template_path: PathBuf,

    /// Synthetic sidecar object for this render, or `None` for a page without
    /// a sidecar.
    pub sidecar: Option<String>,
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

        let entry = PageEntry {
            html_path: site.root().join(&task.template_path),
            sidecar: task.sidecar.clone(),
        };

        let sidecar_value = match site.parse_sidecar_layout(&task.logical_path, &entry) {
            Ok(value) => value,
            Err(err) => {
                diagnostics.push(err);
                continue;
            }
        };

        let props = match site.page_props(&task.logical_path, &entry, &sidecar_value) {
            Ok(props) => props,
            Err(err) => {
                diagnostics.push(site.prop_error_diagnostic(&task.logical_path, err));
                continue;
            }
        };

        let page_source = match site.read_file(&site.root().join(&task.template_path)) {
            Ok(source) => source,
            Err(err) => {
                diagnostics.push(err);
                continue;
            }
        };

        let page_origin = site.root().join(&task.template_path);
        let page_analysis = match Template::parse_page_with_aliases(
            &page_source,
            &page_origin,
            &site.config().aliases,
        ) {
            Ok(analysis) => analysis,
            Err(err) => {
                diagnostics.extend(
                    err.diagnostics
                        .into_iter()
                        .map(|d| site.strip_root_diagnostic(d)),
                );
                continue;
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

        let layout_name: Option<&String> = match sidecar_value.layout.as_ref() {
            Some(Some(name)) => Some(name),
            Some(None) => None,
            None => site.config().layout.as_ref(),
        };

        if layout_name.is_none() && !page_analysis.named_slots.is_empty() {
            diagnostics.push(Diagnostic::new(
                &task.logical_path,
                1,
                1,
                "page has top-level `<template slot=\"...\">` but no layout is selected",
            ));
            continue;
        }

        let (html, nodes) = if let Some(name) = layout_name {
            if is_full_document(&page_analysis.template) {
                diagnostics.push(Diagnostic::new(
                    &task.logical_path,
                    1,
                    1,
                    "full-document pages cannot use a layout",
                ));
                continue;
            }

            let layout_path = site.root().join("layouts").join(format!("{name}.html"));
            let layout_relative = site.strip_root(&layout_path);
            let layout =
                match Template::parse_file_with_aliases(&layout_path, &site.config().aliases) {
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
                        continue;
                    }
                };

            if site.config().prop_check == PropCheck::Strict {
                diagnostics.extend(prop_ops::check(&layout, &props, &layout_relative));
            }

            let body = page_analysis
                .template
                .nodes_with_context(&props, &Slots::default(), &ctx);
            let mut named = BTreeMap::new();

            for name in page_analysis.named_slots.keys() {
                named.insert(
                    name.clone(),
                    page_analysis.named_slot_nodes_with_context(name, &props, &ctx),
                );
            }

            let slots = Slots {
                default: body,
                named,
            };
            let nodes = layout.nodes_with_context(&props, &slots, &ctx);
            (crate::render_nodes(&nodes), nodes)
        } else {
            let nodes = page_analysis
                .template
                .nodes_with_context(&props, &Slots::default(), &ctx);
            (crate::render_nodes(&nodes), nodes)
        };

        for missing in asset_functions.take_missing() {
            diagnostics.push(Diagnostic::new(
                &task.logical_path,
                1,
                1,
                format!("missing static asset `{missing}`"),
            ));
        }

        pages.push(RenderedPage {
            output_path: crate::site::build::output_path_for_page(
                &task.logical_path,
                site.config().url_style,
            ),
            html,
            nodes,
            island_defs: page_island_defs,
            regular_defs: page_regular_defs,
        });
    }

    (pages, diagnostics)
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
