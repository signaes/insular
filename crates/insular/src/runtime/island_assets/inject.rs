use super::*;

/// Inject island `<link>` and `<script>` tags into a rendered page.
///
/// `base_path` is the URL prefix for island assets (e.g. `/islands/` or
/// `/__gallery_islands/`). It must end with a slash.
pub fn inject_island_assets(
    html: &str,
    names: &BTreeSet<String>,
    with_css: &BTreeSet<String>,
    with_js: &BTreeSet<String>,
    base_path: &str,
) -> String {
    let mut css_links = String::new();

    for name in names {
        if with_css.contains(name) {
            css_links.push_str(&format!(
                "<link rel=\"stylesheet\" href=\"{base_path}{name}.css\">\n"
            ));
        }
    }

    let mut js_tags = String::new();

    for name in names {
        if with_js.contains(name) {
            js_tags.push_str(&format!(
                "<script type=\"module\" src=\"{base_path}{name}.js\"></script>\n"
            ));
        }
    }
    js_tags.push_str("<script type=\"module\">\n");
    js_tags.push_str(&format!(
        "  import {{ mountAll }} from \"{base_path}island.js\";\n"
    ));
    js_tags.push_str(&format!(
        "  mountAll(document, document, \"{base_path}\");\n"
    ));
    js_tags.push_str("</script>\n");

    let import_map = format!(
        r#"<script type="importmap">
{{
  "imports": {{
    "@insular/runtime": "{base_path}runtime.js"
  }}
}}
</script>
"#
    );

    let mut result = html.to_string();

    let head_insertion = format!("{import_map}{css_links}");

    if let Some(pos) = result.to_ascii_lowercase().find("</head>") {
        result.insert_str(pos, &head_insertion);
    } else {
        result.insert_str(0, &head_insertion);
    }

    let body_lower = result.to_ascii_lowercase();

    if let Some(pos) = body_lower.find("</body>") {
        result.insert_str(pos, &js_tags);
    } else {
        result.push_str(&js_tags);
    }

    result
}
