use super::helpers::{collect_missing_assets, is_full_document, select_layout};
use super::*;

fn has_orphan_named_slots(layout_name: Option<&String>, has_named_slots: bool) -> bool {
    layout_name.is_none() && has_named_slots
}

pub(super) fn render_html_page(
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

    if has_orphan_named_slots(layout_name, !page_analysis.named_slots.is_empty()) {
        diagnostics.push(Diagnostic::new(
            &task.logical_path,
            1,
            1,
            "page has top-level `<template slot=\"...\">` but no layout is selected",
        ));
    }

    let (html, nodes) = match layout_name {
        Some(name) => {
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
        }
        None => {
            let nodes = page_analysis
                .template
                .nodes_with_context(&props, &Slots::default(), ctx);
            (crate::render_nodes(&nodes), nodes)
        }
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
