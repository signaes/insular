use super::*;

/// Inject regular component `<link>` and `<script>` tags into a rendered page.
///
/// `css_urls` and `js_urls` are already-resolved hashed asset URLs such as
/// `/components/button.a1b2c3d4.css`.
pub fn inject_component_assets(
    html: &str,
    css_urls: &BTreeSet<String>,
    js_urls: &BTreeSet<String>,
) -> String {
    let mut css_links = String::new();

    for url in css_urls {
        css_links.push_str(&format!("<link rel=\"stylesheet\" href=\"{url}\">\n"));
    }

    let mut js_scripts = String::new();

    for url in js_urls {
        js_scripts.push_str(&format!("<script src=\"{url}\"></script>\n"));
    }

    let mut result = html.to_string();

    let head_lower = result.to_ascii_lowercase();

    if let Some(pos) = head_lower.find("</head>") {
        result.insert_str(pos, &css_links);
    } else {
        result.insert_str(0, &css_links);
    }

    let body_lower = result.to_ascii_lowercase();

    if let Some(pos) = body_lower.find("</body>") {
        result.insert_str(pos, &js_scripts);
    } else {
        result.push_str(&js_scripts);
    }

    result
}
