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
