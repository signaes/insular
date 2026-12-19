use super::*;

/// Convert an `insular` runtime value into an `mrk-components` prop value.
pub fn value_to_prop_type(value: &Value) -> mrk_components::PropType {
    match value {
        Value::Null => mrk_components::PropType::Null,
        Value::Bool(b) => mrk_components::PropType::Bool(*b),
        Value::Int(n) => {
            mrk_components::PropType::Number(mrk_components::Number::int(n.to_string()))
        }
        Value::Float(f) => {
            mrk_components::PropType::Number(mrk_components::Number::float(f.to_string()))
        }
        Value::Str(s) => mrk_components::PropType::String(s.clone()),
        Value::List(items) => {
            mrk_components::PropType::List(items.iter().map(value_to_prop_type).collect())
        }
        Value::Map(map) => mrk_components::PropType::Dictionary(
            map.iter()
                .map(|(k, v)| (Cow::Owned(k.clone()), value_to_prop_type(v)))
                .collect(),
        ),
    }
}

/// Render a slice of `mrk` nodes to a single HTML string.
pub fn render_nodes(nodes: &[Node]) -> String {
    nodes.iter().map(Renderable::render).collect()
}

/// Evaluate an `insular` expression with no function registry.
pub fn eval_expr(expr: &insular_core::expr::Expr, props: &Props, locals: &Props) -> Value {
    insular_core::expr::eval(expr, props, locals)
}

/// Escape the five XML/HTML special characters.
fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());

    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Render text chunks to a string, escaping dynamic expression results.
pub fn render_text_string(chunks: &[TextChunk], props: &Props, locals: &Props) -> String {
    let mut out = String::new();

    for chunk in chunks {
        match chunk {
            TextChunk::Static(s) => out.push_str(s),
            TextChunk::Expr(expr) => {
                out.push_str(&escape_html(&eval_expr(expr, props, locals).to_text()));
            }
        }
    }
    out
}

/// Render text chunks to an `mrk::Node::Text` if non-empty.
pub fn render_text_node(chunks: &[TextChunk], props: &Props, locals: &Props) -> Option<Node> {
    let text = render_text_string(chunks, props, locals);

    if is_empty_static_text(&text, chunks) {
        return None;
    }
    Some(Node::Text(Cow::Owned(text)))
}

fn is_empty_static_text(text: &str, chunks: &[TextChunk]) -> bool {
    text.is_empty() && chunks.iter().all(|c| matches!(c, TextChunk::Static(_)))
}

/// Render attribute chunks and produce the `mrk` attribute shape.
pub fn render_attribute(
    name: &str,
    chunks: &[AttrChunk],
    props: &Props,
    locals: &Props,
) -> Option<Attribute> {
    if chunks.is_empty() {
        return None;
    }

    if chunks.len() == 1 {
        match &chunks[0] {
            AttrChunk::Static(s) if s.is_empty() => {
                return Some(Attribute::new(Cow::Owned(name.to_string())));
            }
            AttrChunk::Static(s) => {
                return Some(Attribute::new(Cow::Owned(name.to_string())).value(s.clone()));
            }
            AttrChunk::Expr(expr) => {
                return value_to_attribute(name, &eval_expr(expr, props, locals));
            }
        }
    }

    let mut text = String::new();

    for chunk in chunks {
        match chunk {
            AttrChunk::Static(s) => text.push_str(s),
            AttrChunk::Expr(expr) => {
                text.push_str(&escape_html(&eval_expr(expr, props, locals).to_text()));
            }
        }
    }
    Some(Attribute::new(Cow::Owned(name.to_string())).value(text))
}

/// Convert an `insular` value into an `mrk` attribute (omit, bare, or
/// key-value), matching the interpreter semantics.
pub fn value_to_attribute(name: &str, value: &Value) -> Option<Attribute> {
    match value {
        Value::Null => None,
        Value::Bool(false) => None,
        Value::Bool(true) => Some(Attribute::new(Cow::Owned(name.to_string()))),
        Value::Int(n) => Some(Attribute::new(Cow::Owned(name.to_string())).value(n.to_string())),
        Value::Float(f) => Some(Attribute::new(Cow::Owned(name.to_string())).value(f.to_string())),
        Value::Str(s) => Some(Attribute::new(Cow::Owned(name.to_string())).value(s.clone())),
        Value::List(_) | Value::Map(_) => {
            Some(Attribute::new(Cow::Owned(name.to_string())).value(value.to_json()))
        }
    }
}
