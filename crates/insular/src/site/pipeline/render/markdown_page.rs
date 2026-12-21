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

    let (html, nodes, island_defs, regular_defs) = match layout_name {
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
        }
        None => {
            let nodes = match parse_markdown_body(&body_html, &task.logical_path) {
                Ok(nodes) => nodes,
                Err(err) => return (None, vec![err]),
            };
            (body_html.clone(), nodes, BTreeMap::new(), BTreeMap::new())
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
        island_defs,
        regular_defs,
        markdown_body: Some(parsed.body_markdown.clone()),
    };

    (Some(page), diagnostics)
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
    let parsed = mrk_parse_html::parse_fragment(body_html).map_err(|err| {
        Diagnostic::new(logical_path, 1, 1, format!("markdown HTML error: {err}"))
    })?;
    Ok(parsed.iter().map(mrk_parse_html::to_mrk).collect())
}
