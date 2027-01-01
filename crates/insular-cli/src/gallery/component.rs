//! Component preview route handler.

use std::collections::BTreeSet;
use std::path::Path;

use axum::{
    body::Body,
    extract::{Path as AxumPath, Query, State},
    http::{Response, StatusCode},
};
use insular::site::{island_assets, motion_assets, salt_assets};

use super::pages::discover_themes;
use super::preview::render_component_preview;
use super::util::{
    escape_inline_script, forbidden_response, html_escape, not_found_response, response,
};
use super::{GalleryState, IslandAsset};

/// Render a single component with all of its preview variants.
pub(super) async fn component_handler(
    State(state): State<GalleryState>,
    AxumPath(path): AxumPath<String>,
    Query(params): Query<std::collections::BTreeMap<String, String>>,
) -> Response<Body> {
    let file_path = state.dir.join(&path);

    if !file_path.starts_with(state.dir.as_path()) {
        return forbidden_response();
    }

    if !is_html_component(&file_path) {
        return not_found_response();
    }

    let theme = params.get("theme").cloned();
    let themes = discover_themes(&state.dir);
    let preview =
        render_component_preview(&state.dir, &file_path, &path, theme.as_deref(), &themes);
    let mut html = preview.html;
    let mut generated_assets = preview.generated_assets;
    let sibling_assets = preview.sibling_assets;
    let asset_diagnostics = preview.asset_diagnostics;

    let mut with_css: BTreeSet<String> = BTreeSet::new();
    let mut with_js: BTreeSet<String> = BTreeSet::new();

    for (name, bytes, content_type) in sibling_assets {
        if content_type == "text/css" {
            with_css.insert(name.clone());
        } else {
            with_js.insert(name.clone());
        }
        generated_assets.push((
            format!(
                "{name}.{}",
                if content_type == "text/css" {
                    "css"
                } else {
                    "js"
                }
            ),
            bytes,
            content_type,
        ));
    }

    if !preview.names.is_empty() {
        for (file, bytes) in island_assets::RUNTIME_MODULES {
            generated_assets.push((
                (*file).to_string(),
                bytes.to_vec(),
                "application/javascript",
            ));
        }
    }

    if !preview.salt_usage.is_empty() {
        let salt_bundle = salt_assets::generate_bundle(&preview.salt_usage);
        inject_salt_script(&mut html, &salt_bundle);
    }

    if !preview.motion_usage.is_empty() {
        let motion_bundle = motion_assets::generate_bundle(&preview.motion_usage);
        inject_inline_module(&mut html, &motion_bundle);
        html = motion_assets::inject_motion_rule_styles(&html, &preview.motion_styles);
        html = motion_assets::inject_motion_styles(&html);
    }

    {
        let assets = state.assets.clone();
        let mut guard = assets.write().await;

        for (asset_path, content, content_type) in generated_assets {
            guard.insert(
                asset_path,
                IslandAsset {
                    content,
                    content_type,
                },
            );
        }
    }

    if !asset_diagnostics.is_empty() {
        insert_diagnostics(&mut html, asset_diagnostics);
    }

    if !preview.names.is_empty() {
        html = island_assets::inject_island_assets(
            &html,
            &preview.names,
            &with_css,
            &with_js,
            "/__gallery_islands/",
        );
    }

    response(StatusCode::OK, Some("text/html"), Body::from(html))
}

pub(super) fn inject_salt_script(html: &mut String, salt_bundle: &str) {
    inject_inline_module(html, salt_bundle);
}

pub(super) fn inject_inline_module(html: &mut String, source: &str) {
    let script = format!(
        "<script type=\"module\">{}</script>",
        escape_inline_script(source)
    );
    let body_lower = html.to_ascii_lowercase();

    match body_lower.find("</body>") {
        Some(pos) => html.insert_str(pos, &script),
        None => html.push_str(&script),
    }
}

pub(super) fn insert_diagnostics(html: &mut String, asset_diagnostics: Vec<String>) {
    let mut diagnostic_section =
        String::from("<section class=\"variant\"><h2>Diagnostics</h2><pre class=\"diagnostic\">");

    for message in asset_diagnostics {
        diagnostic_section.push_str(&html_escape(&format!("{message}\n")));
    }
    diagnostic_section.push_str("</pre></section>");

    let insert_pos = html
        .to_ascii_lowercase()
        .find("</main>")
        .unwrap_or(html.len());
    html.insert_str(insert_pos, &diagnostic_section);
}

fn is_html_component(path: &Path) -> bool {
    path.exists() && path.extension().and_then(|s| s.to_str()) == Some("html")
}
