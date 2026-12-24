use super::*;

#[cfg(feature = "site")]
use pulldown_cmark::{Options, Parser};

/// Parse a markdown source file.
///
/// Returns an error with `file:line:col` pointing at the frontmatter if the
/// YAML cannot be parsed.
pub fn parse(source: &str, path: &Path) -> Result<ParsedMarkdown, Diagnostic> {
    #[cfg(feature = "site")]
    {
        let (frontmatter_source, body) = split_frontmatter(source);

        let frontmatter = match frontmatter_source {
            Some(source) => parse_frontmatter(source, path)?,
            None => BTreeMap::new(),
        };

        let body_html = markdown_to_html(body);

        Ok(ParsedMarkdown {
            frontmatter,
            body_markdown: body.to_string(),
            body_html,
        })
    }

    #[cfg(not(feature = "site"))]
    {
        let _ = source;
        Err(Diagnostic::new(
            path,
            1,
            1,
            "markdown parsing requires the `site` feature",
        ))
    }
}

/// Render markdown to HTML with the enabled CommonMark extensions.
#[cfg(feature = "site")]
pub fn markdown_to_html(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, options);
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);
    html
}

/// Rewrite every image/link URL in a markdown body using `rewrite_url`.
///
/// The returned string is still markdown; render it with `markdown_to_html`
/// afterwards.
#[cfg(feature = "site")]
pub fn rewrite_urls(markdown: &str, mut rewrite_url: impl FnMut(&str) -> String) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, options);
    let mut out = String::with_capacity(markdown.len());
    let mut last_end = 0;

    for (event, range) in parser.into_offset_iter() {
        let Some((start, end, url)) = link_range_for_event(&event, range, markdown) else {
            continue;
        };

        out.push_str(&markdown[last_end..start]);
        out.push_str(&rewrite_url(url));
        last_end = end;
    }

    out.push_str(&markdown[last_end..]);
    out
}

#[cfg(feature = "site")]
fn link_range_for_event<'a>(
    event: &'a pulldown_cmark::Event<'_>,
    range: std::ops::Range<usize>,
    markdown: &str,
) -> Option<(usize, usize, &'a str)> {
    let pulldown_cmark::Event::Start(tag) = event else {
        return None;
    };

    link_tag_range(tag, range, markdown)
}

#[cfg(feature = "site")]
fn split_frontmatter(source: &str) -> (Option<&str>, &str) {
    if !source.starts_with("---") {
        return (None, source);
    }

    let after_open = &source[3..];
    let Some(close_pos) = find_frontmatter_close(after_open) else {
        return (None, source);
    };

    let frontmatter = &after_open[..close_pos];
    let body_start = 3 + close_pos + 3;
    let body = if body_start >= source.len() {
        ""
    } else {
        &source[body_start..]
    };

    (Some(frontmatter), body)
}

#[cfg(feature = "site")]
fn find_frontmatter_close(text: &str) -> Option<usize> {
    for (i, ch) in text.char_indices() {
        if !is_frontmatter_delimiter(text, i, ch) {
            continue;
        }

        let after = i + 3;

        if ends_frontmatter_delimiter(text, after) {
            return Some(i);
        }
    }
    None
}

#[cfg(feature = "site")]
fn is_frontmatter_delimiter(text: &str, index: usize, ch: char) -> bool {
    ch == '-' && text[index..].starts_with("---")
}

#[cfg(feature = "site")]
fn ends_frontmatter_delimiter(text: &str, after: usize) -> bool {
    after == text.len() || text[after..].starts_with('\n')
}

#[cfg(feature = "site")]
fn parse_frontmatter(source: &str, path: &Path) -> Result<BTreeMap<String, Value>, Diagnostic> {
    let trimmed = source.trim_start_matches('\n');
    let value: serde_yaml::Value = serde_yaml::from_str(trimmed)
        .map_err(|err| Diagnostic::new(path, 1, 1, format!("invalid YAML frontmatter: {err}")))?;

    let serde_yaml::Value::Mapping(mapping) = value else {
        return Err(Diagnostic::new(
            path,
            1,
            1,
            "YAML frontmatter must be an object",
        ));
    };

    let mut out = BTreeMap::new();

    for (key, val) in mapping {
        let serde_yaml::Value::String(key) = key else {
            continue;
        };
        out.insert(key, yaml_to_value(val));
    }

    Ok(out)
}

#[cfg(feature = "site")]
fn yaml_to_value(value: serde_yaml::Value) -> Value {
    match value {
        serde_yaml::Value::Null => Value::Null,
        serde_yaml::Value::Bool(b) => Value::Bool(b),
        serde_yaml::Value::Number(n) => match n.as_i64() {
            Some(i) => Value::Int(i),
            None => n.as_f64().map(Value::Float).unwrap_or(Value::Null),
        },
        serde_yaml::Value::String(s) => Value::from(s),
        serde_yaml::Value::Sequence(seq) => {
            Value::List(seq.into_iter().map(yaml_to_value).collect())
        }
        serde_yaml::Value::Mapping(map) => Value::Map(
            map.into_iter()
                .filter_map(|(k, v)| match k {
                    serde_yaml::Value::String(s) => Some((s, yaml_to_value(v))),
                    _ => None,
                })
                .collect(),
        ),
        serde_yaml::Value::Tagged(tagged) => yaml_to_value(tagged.value),
    }
}

#[cfg(feature = "site")]
fn link_tag_range<'a>(
    tag: &'a pulldown_cmark::Tag<'_>,
    range: std::ops::Range<usize>,
    markdown: &str,
) -> Option<(usize, usize, &'a str)> {
    let (url, link_range) = match tag {
        pulldown_cmark::Tag::Link { dest_url, .. } => (dest_url.as_ref(), range),
        pulldown_cmark::Tag::Image { dest_url, .. } => (dest_url.as_ref(), range),
        _ => return None,
    };

    let link_text = &markdown[link_range.start..link_range.end];
    let url_start = link_text.find(url)?;
    let absolute_start = link_range.start + url_start;
    Some((absolute_start, absolute_start + url.len(), url))
}
