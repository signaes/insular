//! Synchronous rendering of a component preview page and its asset plan.

use std::collections::BTreeMap;
use std::path::Path;

use insular::site::{island_assets, motion_assets, salt_assets};
use insular_core::{Template, TemplateError};

use super::ComponentPreview;
use super::assets::{collect_self_island_assets, plan_island_assets};
use super::styles::GALLERY_CSS;
use super::util::{escape_href_path, html_escape};
use super::variant::{build_theme_toolbar, render_variant_section};

/// Render a component preview document and plan the island assets it needs.
///
/// This is a synchronous helper so that `insular::Template` (which contains
/// `Rc<ComponentDef>`) never lives inside the async handler future.
pub(super) fn render_component_preview(
    dir: &Path,
    file_path: &Path,
    path: &str,
    selected_theme: Option<&str>,
    themes: &[(String, String)],
) -> ComponentPreview {
    let mut body = String::new();
    let mut diagnostics: Vec<String> = Vec::new();

    let (variants, previews_failed) =
        match insular::site::components::list_preview_variants(file_path) {
            Ok(variants) => (variants, false),
            Err(errors) => {
                diagnostics.extend(errors.into_iter().map(|error| error.to_string()));
                (Vec::new(), true)
            }
        };

    let relative = path.replace('\\', "/");
    let group = insular::site::components::component_group(&relative);

    let css_path = file_path.with_extension("css");
    let css_link = if css_path.is_file() {
        let css_relative =
            insular::site::components::relative_path(dir, &css_path).unwrap_or_default();
        format!(
            "<link rel=\"stylesheet\" href=\"/css/{}\">\n",
            escape_href_path(&css_relative)
        )
    } else {
        String::new()
    };

    let self_island = island_assets::island_name_for(file_path)
        .filter(|_| file_path.with_extension("js").is_file());

    let template = match Template::parse_file(file_path) {
        Ok(template) => Some(template),
        Err(TemplateError {
            diagnostics: template_diagnostics,
        }) => {
            for diagnostic in template_diagnostics {
                diagnostics.push(format!(
                    "{}:{}:{}: {}",
                    diagnostic.path.display(),
                    diagnostic.line,
                    diagnostic.column,
                    diagnostic.message
                ));
            }
            None
        }
    };

    let render_default = variants.is_empty() && !previews_failed;

    if let Some(template) = default_variant_template(&template, render_default) {
        body.push_str(&render_variant_section(
            template,
            None,
            &BTreeMap::new(),
            self_island.as_deref(),
        ));
    }

    if let Some(template) = &template {
        for variant in variants {
            body.push_str(&render_variant_section(
                template,
                variant.name,
                &variant.props,
                self_island.as_deref(),
            ));
        }
    }

    body.push_str(&diagnostics_section(&diagnostics));

    let theme_link = selected_theme
        .and_then(|stem| themes.iter().find(|(s, _)| s == stem))
        .map(|(_, relative)| {
            format!(
                "<link rel=\"stylesheet\" href=\"/css/{}\">\n",
                escape_href_path(relative)
            )
        })
        .unwrap_or_default();

    let theme_attrs = selected_theme
        .map(|stem| format!(" data-theme=\"{}\"", html_escape(stem)))
        .unwrap_or_default();

    let theme_toolbar = build_theme_toolbar(themes, selected_theme);

    let mut html = String::from("<!DOCTYPE html><html lang=\"en\"");
    html.push_str(&theme_attrs);
    html.push_str(
        "><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\
         <title>Component Gallery</title><style>",
    );
    html.push_str(GALLERY_CSS);
    html.push_str("</style>");
    html.push_str(&css_link);
    html.push_str(&theme_link);
    html.push_str("</head><body class=\"gallery\"><header>");
    html.push_str(&format!(
        "<nav><a href=\"/\">Gallery</a> / <span>{}</span></nav>\n",
        html_escape(&relative)
    ));
    html.push_str(&theme_toolbar);
    html.push_str(&format!("<h1>{}</h1>", html_escape(&relative)));
    html.push_str(&format!(
        "<p class=\"meta\">group: {} · <a href=\"/raw/{}\">raw source</a></p>\n",
        html_escape(&group),
        escape_href_path(&relative)
    ));
    html.push_str("</header><main>\n");
    html.push_str(&body);
    html.push_str("</main><script src=\"/__gallery_overlay__\"></script></body></html>");

    let names = island_assets::collect_island_names(&html);
    let (mut generated_assets, mut sibling_assets, mut asset_diagnostics) =
        (Vec::new(), Vec::new(), Vec::new());

    if let Some(ref template) = template {
        let (generated, reads, diagnostics) = plan_island_assets(template, &names);
        generated_assets.extend(generated);
        sibling_assets.extend(reads);
        asset_diagnostics.extend(diagnostics);
    }

    let self_island_inputs = self_island_context(template.as_ref(), self_island.as_deref());

    if let Some((template, name)) = self_island_inputs {
        collect_self_island_assets(
            template,
            file_path,
            name,
            &mut generated_assets,
            &mut sibling_assets,
            &mut asset_diagnostics,
        );
    }

    let salt_usage = salt_assets::collect_usage(&html);
    let motion_usage = motion_assets::collect_usage(&html);
    let motion_styles = motion_assets::collect_styles_from_html(&html);

    ComponentPreview {
        html,
        names,
        generated_assets,
        sibling_assets,
        asset_diagnostics,
        salt_usage,
        motion_usage,
        motion_styles,
    }
}

fn diagnostics_section(diagnostics: &[String]) -> String {
    if diagnostics.is_empty() {
        return String::new();
    }

    let mut section =
        String::from("<section class=\"variant\"><h2>Diagnostics</h2><pre class=\"diagnostic\">");

    for message in diagnostics {
        section.push_str(&html_escape(&format!("{message}\n")));
    }

    section.push_str("</pre></section>");
    section
}

fn default_variant_template(
    template: &Option<Template>,
    variants_empty: bool,
) -> Option<&Template> {
    if variants_empty {
        template.as_ref()
    } else {
        None
    }
}

fn self_island_context<'a>(
    template: Option<&'a Template>,
    self_island: Option<&'a str>,
) -> Option<(&'a Template, &'a str)> {
    Some((template?, self_island?))
}
