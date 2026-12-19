//! Rendering of a single component preview variant section.

use insular_core::{Props, Slots, Template, Value};

use super::util::html_escape;

/// Render one variant section, including its name, props summary, and output.
///
/// When `self_island` is provided, the rendered preview is wrapped in a
/// `data-insular-island` container so the client-side runtime can hydrate it.
pub(super) fn render_variant_section(
    template: &Template,
    name: Option<String>,
    props: &Props,
    self_island: Option<&str>,
) -> String {
    let title = match &name {
        Some(n) => format!("Variant: {n}"),
        None => "Default variant".to_string(),
    };

    let mut section = String::from("<section class=\"variant\">");
    section.push_str(&format!("<h2>{}</h2>\n", html_escape(&title)));

    let rendered = template.render(props, &Slots::default());
    let preview = match self_island {
        Some(island) => {
            let props_json = insular_core::json::encode(&Value::Map(props.clone()));
            format!(
                "<div data-insular-island=\"{}\" data-insular-props='{}'>{rendered}</div>",
                html_escape(island),
                html_escape(&props_json)
            )
        }
        None => rendered,
    };

    section.push_str("<div class=\"preview\">");
    section.push_str(&preview);
    section.push_str("</div>\n");

    section.push_str("<details><summary>Props</summary><pre class=\"props\">");
    section.push_str(&html_escape(&insular_core::json::encode(&Value::Map(
        props.clone(),
    ))));
    section.push_str("</pre></details>\n");

    section.push_str("</section>\n");
    section
}

pub(super) fn build_theme_toolbar(
    themes: &[(String, String)],
    selected_theme: Option<&str>,
) -> String {
    if themes.is_empty() {
        return String::new();
    }

    let mut options = String::from("<option value=\"\">Theme: default</option>\n");

    for (stem, _) in themes {
        let selected = if selected_theme == Some(stem.as_str()) {
            " selected"
        } else {
            ""
        };
        options.push_str(&format!(
            "<option value=\"{}\"{selected}>{}</option>\n",
            html_escape(stem),
            html_escape(stem)
        ));
    }
    format!(
        "<form class=\"theme-toolbar\" method=\"get\"><label>Theme \
\
         <select name=\"theme\" onchange=\"window.location.search = this.value ? `?theme=${{this.value}}` : ''\">\n\
         {options}</select></label> \
         <button type=\"submit\">Apply</button></form>\n"
    )
}
