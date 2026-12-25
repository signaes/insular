use super::helpers::collect_missing_assets;
use super::*;

pub(super) fn render_markdown_page(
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

    let mut props = match site.markdown_props(&task.logical_path, &parsed, &sidecar_value) {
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

    let body = match markdown::parse_body(
        &body_markdown,
        parsed.body_line_offset,
        parsed.body_column_offset,
        &md_path,
        &task.logical_path,
        &site.config().aliases,
    ) {
        Ok(body) => body,
        Err(err) => {
            return (
                None,
                err.diagnostics
                    .into_iter()
                    .map(|d| site.strip_root_diagnostic(d))
                    .collect(),
            );
        }
    };

    if site.config().prop_check == PropCheck::Strict {
        for diagnostic in prop_ops::check(body.template(), &props, &task.logical_path) {
            diagnostics.push(body.relocate_prop_diagnostic(diagnostic));
        }
    }

    let (mut page_island_defs, mut page_regular_defs) =
        component_assets::collect_component_defs(body.template().analyzed());

    let named_slot_names = body.named_slot_names();
    let body_nodes = body
        .template()
        .nodes_with_context(&props, &Slots::default(), ctx);
    let rendered_body = crate::render_nodes(&body_nodes);
    set_page_content(&mut props, &rendered_body);

    let layout_name = match select_markdown_layout(
        &parsed,
        &sidecar_value,
        site.config().layout.as_ref(),
        &md_path,
    ) {
        Ok(name) => name,
        Err(err) => return (None, vec![err]),
    };

    let (html, nodes) = match layout_name {
        Some(name) => {
            let layout_path = site.root().join("layouts").join(format!("{name}.html"));
            let layout_relative = site.strip_root(&layout_path);
            let layout =
                match Template::parse_file_with_aliases(&layout_path, &site.config().aliases) {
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
            page_island_defs.extend(layout_island_defs);
            page_regular_defs.extend(layout_regular_defs);

            if site.config().prop_check == PropCheck::Strict {
                diagnostics.extend(prop_ops::check(&layout, &props, &layout_relative));
            }

            let mut named = BTreeMap::new();

            for name in named_slot_names {
                named.insert(
                    name.clone(),
                    body.named_slot_nodes_with_context(&name, &props, ctx),
                );
            }

            let slots = Slots {
                default: body_nodes,
                named,
            };
            let nodes = layout.nodes_with_context(&props, &slots, ctx);
            (crate::render_nodes(&nodes), nodes)
        }
        None => {
            if !named_slot_names.is_empty() {
                diagnostics.push(Diagnostic::new(
                    &task.logical_path,
                    1,
                    1,
                    "page has top-level `<template slot=\"...\">` but no layout is selected",
                ));
            }

            (rendered_body, body_nodes)
        }
    };

    diagnostics.extend(collect_missing_assets(asset_functions, &task.logical_path));

    let page = RenderedPage {
        output_path: crate::site::build::output_path_for_page(
            &task.logical_path,
            site.config().url_style,
        ),
        html,
        nodes,
        island_defs: page_island_defs,
        regular_defs: page_regular_defs,
        markdown_body: Some(parsed.body_markdown.clone()),
    };

    (Some(page), diagnostics)
}

fn set_page_content(props: &mut insular_core::Props, html: &str) {
    if let Some(Value::Map(page)) = props.get_mut("page") {
        page.insert("content".to_string(), Value::from(html.to_string()));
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
