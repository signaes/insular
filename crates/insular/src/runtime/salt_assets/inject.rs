use super::SaltUsage;

/// Inject a `<script type="module" src="<src>"></script>` tag before
/// `</body>` when the page uses salt.
pub fn inject_salt_script(html: &str, src: &str) -> String {
    let tag = format!(r#"<script type="module" src="{src}"></script>"#);
    let body_lower = html.to_ascii_lowercase();

    if let Some(pos) = body_lower.find("</body>") {
        let mut result = html.to_string();
        result.insert_str(pos, &tag);
        result
    } else {
        format!("{html}{tag}")
    }
}

/// Inject a `<script type="module" src="<src>"></script>` element into a
/// rendered `mrk::Node` tree.
///
/// The script element is appended as the last child of the first `<body>`
/// element found in the tree. When the tree has no `<body>` element it is
/// appended at the end of the top-level node list, mirroring
/// [`inject_salt_script`]. An empty usage returns the tree unchanged so pages
/// without salt load no script.
pub fn inject_salt_script_nodes(
    nodes: &[mrk::Node],
    usage: &SaltUsage,
    src: &str,
) -> Vec<mrk::Node> {
    if usage.is_empty() {
        return nodes.to_vec();
    }

    let script = salt_script_element(src);
    let mut result = nodes.to_vec();

    if !append_script_to_body(&mut result, &script) {
        result.push(mrk::Node::Element(script));
    }

    result
}

fn salt_script_element(src: &str) -> mrk::Element {
    mrk::Element::new("script").append_attrs(vec![
        mrk::attr("type").value("module"),
        mrk::attr("src").value(src.to_string()),
    ])
}

fn append_script_to_body(nodes: &mut [mrk::Node], script: &mrk::Element) -> bool {
    for node in nodes {
        let mrk::Node::Element(el) = node else {
            continue;
        };

        if el.name.as_str().eq_ignore_ascii_case("body") {
            el.children.push(mrk::Node::Element(script.clone()));
            return true;
        }

        if append_script_to_body(&mut el.children, script) {
            return true;
        }
    }

    false
}

pub(super) fn decode_html_entities(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();

    while let Some(ch) = chars.next() {
        if ch == '&' {
            let entity = take_entity(&mut chars);

            match entity.as_str() {
                "quot" => out.push('"'),
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "#39" | "apos" => out.push('\''),
                _ => {
                    out.push('&');
                    out.push_str(&entity);
                    out.push(';');
                }
            }
        } else {
            out.push(ch);
        }
    }

    out
}

fn take_entity(chars: &mut std::str::Chars<'_>) -> String {
    let mut entity = String::new();

    for next in chars {
        if next == ';' {
            break;
        }
        entity.push(next);
    }

    entity
}
