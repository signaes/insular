//! Interpreter: renders an analyzed template to `mrk::Node` trees.

use std::borrow::Cow;
use std::collections::BTreeMap;

use mrk::Renderable;

use crate::Value;
use crate::expr::{ExprFunctions, NoFunctions, eval_with_functions};
use crate::json;
use crate::template::ast::{
    AnalyzedSlots, AttrChunk, Attribute, ComponentCall, Directive, Element, Node, SaltArg,
    SaltBinding, Template, TextChunk,
};

/// Context passed through rendering.
///
/// The context carries the expression function registry so that calls such as
/// `static(...)` can resolve without relying on thread-local state.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    /// Function registry available to expressions during rendering.
    pub functions: &'a dyn ExprFunctions,
}

impl Default for Context<'_> {
    fn default() -> Self {
        static NO_FUNCTIONS: NoFunctions = NoFunctions;
        Self {
            functions: &NO_FUNCTIONS,
        }
    }
}

/// Render a template to a string.
pub fn render(
    template: &Template,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
) -> String {
    render_with_context(template, props, slots, &Context::default())
}

/// Render a template to a string with an explicit function registry.
pub fn render_with_context(
    template: &Template,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    ctx: &Context,
) -> String {
    let nodes = render_nodes_with_context(&template.roots, props, slots, ctx);
    nodes.iter().map(mrk::Node::render).collect()
}

/// Render a sequence of analyzed nodes.
pub fn render_nodes(
    nodes: &[Node],
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
) -> Vec<mrk::Node> {
    render_nodes_with_context(nodes, props, slots, &Context::default())
}

/// Render a sequence of analyzed nodes with an explicit function registry.
pub fn render_nodes_with_context(
    nodes: &[Node],
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    ctx: &Context,
) -> Vec<mrk::Node> {
    render_node_list(nodes, props, slots, &BTreeMap::new(), ctx)
}

fn render_node_list(
    nodes: &[Node],
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    let mut out = Vec::new();
    let mut i = 0;

    while i < nodes.len() {
        let consumed = render_node_at(&mut out, nodes, i, props, slots, locals, ctx);
        i += consumed.unwrap_or(1);
    }

    out
}

fn render_node_at(
    out: &mut Vec<mrk::Node>,
    nodes: &[Node],
    i: usize,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<usize> {
    let node = &nodes[i];

    match node {
        Node::Raw(raw) => out.push(raw.clone()),
        Node::Doctype(decl) => out.push(mrk::Node::Raw(decl.clone().into())),
        Node::Comment(content) => {
            out.push(mrk::Node::Raw(format!("<!--{content}-->").into()));
        }
        Node::Text(chunks) => {
            if let Some(text) = render_text_with_locals(chunks, props, locals, ctx) {
                out.push(text);
            }
        }
        Node::Element(el) => {
            if el.name == "slot" {
                out.extend(render_slot(el, props, slots, locals, ctx));
            } else if el.has_directive("if") {
                render_branch(out, nodes, i, props, slots, locals, ctx);
                return Some(branch_len(nodes, i));
            } else if el.has_directive("else-if") || el.has_directive("else") {
                // These are consumed by the leading `:if`; skip silently.
                return Some(1);
            } else if let Some(Directive::Each {
                binding,
                index,
                expr,
            }) = el
                .directives
                .iter()
                .find(|d| matches!(d, Directive::Each { .. }))
            {
                out.extend(render_each(
                    el,
                    binding,
                    index.as_deref(),
                    expr,
                    props,
                    slots,
                    ctx,
                ));
            } else if let Some(node) = render_element(el, props, slots, locals, ctx) {
                out.push(node);
            }
        }
        Node::Component(call) => {
            if call
                .directives
                .iter()
                .any(|d| matches!(d, Directive::If(_)))
            {
                render_branch(out, nodes, i, props, slots, locals, ctx);
                return Some(branch_len(nodes, i));
            } else if call
                .directives
                .iter()
                .any(|d| matches!(d, Directive::ElseIf(_) | Directive::Else))
            {
                return Some(1);
            } else if let Some(Directive::Each {
                binding,
                index,
                expr,
            }) = call
                .directives
                .iter()
                .find(|d| matches!(d, Directive::Each { .. }))
            {
                out.extend(render_component_each(
                    call,
                    binding,
                    index.as_deref(),
                    expr,
                    props,
                    slots,
                    locals,
                    ctx,
                ));
            } else {
                out.extend(render_component(call, props, slots, locals, ctx));
            }
        }
    }

    Some(1)
}

fn branch_len(nodes: &[Node], start: usize) -> usize {
    let mut len = 1;

    while start + len < nodes.len() {
        match &nodes[start + len] {
            Node::Element(el) if el.has_directive("else-if") || el.has_directive("else") => {
                len += 1;
                if el.has_directive("else") {
                    break;
                }
                continue;
            }
            Node::Component(call)
                if call
                    .directives
                    .iter()
                    .any(|d| matches!(d, Directive::ElseIf(_) | Directive::Else)) =>
            {
                len += 1;
                if call.directives.iter().any(|d| matches!(d, Directive::Else)) {
                    break;
                }
                continue;
            }
            _ => break,
        }
    }

    len
}

fn render_branch(
    out: &mut Vec<mrk::Node>,
    nodes: &[Node],
    start: usize,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) {
    let len = branch_len(nodes, start);

    for node in nodes.iter().skip(start).take(len) {
        let condition = match node {
            Node::Element(el) if el.has_directive("else") => Some(true),
            Node::Component(call)
                if call.directives.iter().any(|d| matches!(d, Directive::Else)) =>
            {
                Some(true)
            }
            Node::Element(el) => el
                .directives
                .iter()
                .find_map(|d| match d {
                    Directive::If(expr) => Some(expr),
                    Directive::ElseIf(expr) => Some(expr),
                    _ => None,
                })
                .map(|expr| eval_with_functions(expr, props, locals, ctx.functions).is_truthy()),
            Node::Component(call) => call
                .directives
                .iter()
                .find_map(|d| match d {
                    Directive::If(expr) => Some(expr),
                    Directive::ElseIf(expr) => Some(expr),
                    _ => None,
                })
                .map(|expr| eval_with_functions(expr, props, locals, ctx.functions).is_truthy()),
            _ => None,
        };

        if condition == Some(true) {
            match node {
                Node::Element(el) => {
                    if let Some(rendered) = render_element(el, props, slots, locals, ctx) {
                        out.push(rendered);
                    }
                }
                Node::Component(call) => {
                    out.extend(render_component(call, props, slots, locals, ctx));
                }
                _ => {}
            }
            break;
        }
    }
}

fn render_element(
    el: &Element,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<mrk::Node> {
    if el.name == "template" {
        return Some(mrk::Node::Element(mrk::Element {
            name: Cow::Owned(el.local_name.clone()),
            attributes: Vec::new(),
            children: render_nodes_with_locals(&el.children, props, slots, locals, ctx),
        }));
    }

    if let Some(Directive::If(expr)) = el.directives.iter().find(|d| matches!(d, Directive::If(_)))
        && !eval_with_functions(expr, props, locals, ctx.functions).is_truthy()
    {
        return None;
    }

    if let Some(Directive::Html(expr)) = el
        .directives
        .iter()
        .find(|d| matches!(d, Directive::Html(_)))
    {
        let mut element = build_element_with_locals(el, props, slots, locals, ctx);
        element.children = vec![mrk::Node::Raw(
            eval_with_functions(expr, props, locals, ctx.functions)
                .to_text()
                .into(),
        )];
        return Some(mrk::Node::Element(element));
    }

    Some(mrk::Node::Element(build_element_with_locals(
        el, props, slots, locals, ctx,
    )))
}

fn build_attribute_with_locals(
    attr: &Attribute,
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<mrk::Attribute> {
    match render_attribute_value(&attr.value, props, locals, ctx) {
        AttributeValue::Omit => None,
        AttributeValue::Bare => Some(mrk::Attribute::new(Cow::Owned(attr.name.clone()))),
        AttributeValue::String(text) => {
            Some(mrk::Attribute::new(Cow::Owned(attr.name.clone())).value(text))
        }
    }
}

enum AttributeValue {
    Omit,
    Bare,
    String(String),
}

fn render_attribute_value(
    chunks: &[AttrChunk],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> AttributeValue {
    if chunks.is_empty() {
        return AttributeValue::Omit;
    }

    if chunks.len() == 1 {
        match &chunks[0] {
            AttrChunk::Static(s) if s.is_empty() => return AttributeValue::Bare,
            AttrChunk::Static(s) => return AttributeValue::String(s.clone()),
            AttrChunk::Expr(expr) => {
                let value = eval_with_functions(expr, props, locals, ctx.functions);
                return value_to_attribute(&value);
            }
        }
    }

    let mut text = String::new();

    for chunk in chunks {
        match chunk {
            AttrChunk::Static(s) => text.push_str(s),
            AttrChunk::Expr(expr) => {
                text.push_str(&eval_with_functions(expr, props, locals, ctx.functions).to_text())
            }
        }
    }

    AttributeValue::String(text)
}

fn value_to_attribute(value: &Value) -> AttributeValue {
    match value {
        Value::Null => AttributeValue::Omit,
        Value::Bool(false) => AttributeValue::Omit,
        Value::Bool(true) => AttributeValue::Bare,
        Value::Int(n) => AttributeValue::String(n.to_string()),
        Value::Float(f) => AttributeValue::String(f.to_string()),
        Value::Str(s) => AttributeValue::String(s.to_string()),
        Value::List(_) | Value::Map(_) => AttributeValue::String(value.to_json()),
    }
}

fn render_each(
    el: &Element,
    binding: &str,
    index: Option<&str>,
    expr: &crate::expr::Expr,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    ctx: &Context,
) -> Vec<mrk::Node> {
    let list = eval_with_functions(expr, props, &BTreeMap::new(), ctx.functions);
    let Value::List(items) = list else {
        return Vec::new();
    };

    let mut out = Vec::new();

    for (i, item) in items.into_iter().enumerate() {
        let mut locals = BTreeMap::new();
        locals.insert(binding.to_string(), item);
        if let Some(name) = index {
            locals.insert(name.to_string(), Value::Int(i as i64));
        }

        if let Some(node) = render_each_item(el, props, slots, &locals, ctx) {
            out.push(node);
        }
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn render_component_each(
    call: &ComponentCall,
    binding: &str,
    index: Option<&str>,
    expr: &crate::expr::Expr,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    let list = eval_with_functions(expr, props, locals, ctx.functions);
    let Value::List(items) = list else {
        return Vec::new();
    };

    let mut out = Vec::new();

    for (i, item) in items.into_iter().enumerate() {
        let mut iteration_locals = locals.clone();
        iteration_locals.insert(binding.to_string(), item);
        if let Some(name) = index {
            iteration_locals.insert(name.to_string(), Value::Int(i as i64));
        }
        out.extend(render_component(call, props, slots, &iteration_locals, ctx));
    }

    out
}

fn render_each_item(
    el: &Element,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<mrk::Node> {
    if el.name == "template" {
        return Some(mrk::Node::Element(mrk::Element {
            name: Cow::Owned(el.local_name.clone()),
            attributes: Vec::new(),
            children: render_nodes_with_locals(&el.children, props, slots, locals, ctx),
        }));
    }

    if let Some(Directive::If(expr)) = el.directives.iter().find(|d| matches!(d, Directive::If(_)))
        && !eval_with_functions(expr, props, locals, ctx.functions).is_truthy()
    {
        return None;
    }

    if let Some(Directive::Html(expr)) = el
        .directives
        .iter()
        .find(|d| matches!(d, Directive::Html(_)))
    {
        let mut element = build_element_with_locals(el, props, slots, locals, ctx);
        element.children = vec![mrk::Node::Raw(
            eval_with_functions(expr, props, locals, ctx.functions)
                .to_text()
                .into(),
        )];
        return Some(mrk::Node::Element(element));
    }

    Some(mrk::Node::Element(build_element_with_locals(
        el, props, slots, locals, ctx,
    )))
}

fn build_element_with_locals(
    el: &Element,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> mrk::Element {
    let mut attributes = Vec::new();

    for attr in &el.attributes {
        if let Some(mrk_attr) = build_attribute_with_locals(attr, props, locals, ctx) {
            attributes.push(mrk_attr);
        }
    }

    for binding in &el.salt {
        attributes.push(build_salt_attribute(binding));
    }

    if let Some(Directive::Bridge(value)) = el
        .directives
        .iter()
        .find(|d| matches!(d, Directive::Bridge(_)))
    {
        let attr_name = if el.name == "a" {
            "data-insular-bridge-link"
        } else {
            "data-insular-bridge-form"
        };
        attributes.push(
            mrk::Attribute::new(Cow::Owned(attr_name.to_string()))
                .value(bridge_directive_value(value)),
        );
    }

    if let Some(Directive::BridgeStream(url)) = el
        .directives
        .iter()
        .find(|d| matches!(d, Directive::BridgeStream(_)))
    {
        attributes.push(
            mrk::Attribute::new(Cow::Owned("data-insular-bridge-stream".to_string()))
                .value(url.clone()),
        );
    }

    mrk::Element {
        name: Cow::Owned(el.local_name.clone()),
        attributes,
        children: render_nodes_with_locals(&el.children, props, slots, locals, ctx),
    }
}

fn bridge_directive_value(raw: &str) -> String {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return "{}".to_string();
    }

    if trimmed.starts_with('{') {
        return trimmed.to_string();
    }

    let mut map = BTreeMap::new();
    map.insert(
        "target".to_string(),
        crate::Value::from(trimmed.to_string()),
    );
    json::encode(&crate::Value::Map(map))
}

fn build_salt_attribute(binding: &SaltBinding) -> mrk::Attribute {
    let name = format!("data-insular-salt-{}", binding.event);
    let value = salt_binding_value(binding);
    mrk::Attribute::new(Cow::Owned(name)).value(value)
}

fn salt_binding_value(binding: &SaltBinding) -> String {
    let m = crate::Value::List(
        binding
            .modifiers
            .iter()
            .map(|s| crate::Value::from(s.clone()))
            .collect(),
    );

    let f = crate::Value::List(
        binding
            .filters
            .iter()
            .map(|s| crate::Value::from(s.clone()))
            .collect(),
    );

    let mut a_items = Vec::new();
    if let Some(action) = &binding.action {
        a_items.push(crate::Value::from(action.name.clone()));
        for arg in &action.args {
            a_items.push(salt_arg_value(arg));
        }
    }
    let a = crate::Value::List(a_items);

    let mut map = BTreeMap::new();
    map.insert("m".to_string(), m);
    map.insert("f".to_string(), f);
    map.insert("a".to_string(), a);

    json::encode(&crate::Value::Map(map))
}

fn salt_arg_value(arg: &SaltArg) -> crate::Value {
    match arg {
        SaltArg::String(s) => crate::Value::from(s.clone()),
        SaltArg::Strings(list) => {
            crate::Value::List(list.iter().map(|s| crate::Value::from(s.clone())).collect())
        }
        SaltArg::Object(s) => crate::Value::from(s.clone()),
        SaltArg::Scope { kind, selector } => {
            let kind_str = match kind {
                crate::template::ast::ScopeKind::Parent => "parent",
                crate::template::ast::ScopeKind::Closest => "closest",
                crate::template::ast::ScopeKind::Children => "children",
                crate::template::ast::ScopeKind::Siblings => "siblings",
            };
            let mut scope = BTreeMap::new();
            scope.insert("kind".to_string(), crate::Value::from(kind_str));
            if let Some(selector) = selector {
                scope.insert("selector".to_string(), crate::Value::from(selector.clone()));
            }
            let mut obj = BTreeMap::new();
            obj.insert("_salt_scope".to_string(), crate::Value::Map(scope));
            crate::Value::Map(obj)
        }
    }
}

fn render_nodes_with_locals(
    nodes: &[Node],
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    render_node_list(nodes, props, slots, locals, ctx)
}

fn render_text_with_locals(
    chunks: &[TextChunk],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<mrk::Node> {
    let mut text = String::new();

    for chunk in chunks {
        match chunk {
            TextChunk::Static(s) => text.push_str(s),
            TextChunk::Expr(expr) => {
                text.push_str(&eval_with_functions(expr, props, locals, ctx.functions).to_text())
            }
        }
    }

    if text.is_empty() && chunks.iter().all(|c| matches!(c, TextChunk::Static(_))) {
        None
    } else {
        Some(mrk::Node::Text(text.into()))
    }
}

fn render_slot(
    el: &Element,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    let name = el
        .attributes
        .iter()
        .find(|attr| attr.name == "name")
        .and_then(|attr| attr.value.first())
        .map(|chunk| match chunk {
            AttrChunk::Static(s) => s.clone(),
            AttrChunk::Expr(expr) => {
                eval_with_functions(expr, props, locals, ctx.functions).to_text()
            }
        });

    let content = match name {
        Some(name) => slots.named.get(&name).cloned(),
        None => {
            if slots.default.is_empty() {
                None
            } else {
                Some(slots.default.clone())
            }
        }
    };

    let fallback = content.unwrap_or_else(|| el.children.clone());
    render_nodes_with_locals(&fallback, props, slots, locals, ctx)
}

fn render_slot_content(
    nodes: &[Node],
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<Node> {
    render_nodes_with_locals(nodes, props, slots, locals, ctx)
        .into_iter()
        .map(Node::Raw)
        .collect()
}

fn render_component(
    call: &ComponentCall,
    props: &BTreeMap<String, Value>,
    outer_slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    let mut component_props = BTreeMap::new();

    for (name, chunks) in &call.props {
        if let Some(value) = prop_value(chunks, props, locals, ctx) {
            component_props.insert(name.clone(), value);
        }
    }

    let component_slots = AnalyzedSlots {
        default: render_slot_content(&call.default_slot, props, outer_slots, locals, ctx),
        named: call
            .named_slots
            .iter()
            .map(|(name, nodes)| {
                (
                    name.clone(),
                    render_slot_content(nodes, props, outer_slots, locals, ctx),
                )
            })
            .collect(),
    };

    let mut rendered = render_nodes_with_context(
        &call.def.template.roots,
        &component_props,
        &component_slots,
        ctx,
    );

    apply_forwarded(&mut rendered, &call.forwarded, props, locals, ctx);

    apply_component_stamp(
        &mut rendered,
        &call.def.tag,
        call.def.scope_class.as_deref(),
    );

    if let Some(island) = &call.island {
        apply_island(&mut rendered, island, &component_props);
    }

    rendered
}

fn prop_value(
    chunks: &[AttrChunk],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<Value> {
    if chunks.len() == 1 {
        match &chunks[0] {
            AttrChunk::Static(s) if s.is_empty() => return Some(Value::Bool(true)),
            AttrChunk::Static(s) => return Some(Value::from(s.clone())),
            AttrChunk::Expr(expr) => {
                return Some(eval_with_functions(expr, props, locals, ctx.functions));
            }
        }
    }

    let mut text = String::new();

    for chunk in chunks {
        match chunk {
            AttrChunk::Static(s) => text.push_str(s),
            AttrChunk::Expr(expr) => {
                text.push_str(&eval_with_functions(expr, props, locals, ctx.functions).to_text())
            }
        }
    }

    Some(Value::from(text))
}

fn apply_forwarded(
    nodes: &mut [mrk::Node],
    forwarded: &[Attribute],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) {
    for node in nodes {
        if let mrk::Node::Element(el) = node {
            for attr in forwarded {
                let value = render_attribute_value(&attr.value, props, locals, ctx);
                apply_forwarded_value(el, &attr.name, value);
            }
        }
    }
}

fn apply_forwarded_value(el: &mut mrk::Element, name: &str, value: AttributeValue) {
    match value {
        AttributeValue::Omit => {
            remove_attribute(el, name);
        }
        AttributeValue::Bare => {
            set_attribute(el, name, None);
        }
        AttributeValue::String(value) => match name {
            "class" => {
                let merged = match get_attribute_value(el, "class") {
                    Some(existing) if !existing.is_empty() => format!("{existing} {value}"),
                    _ => value,
                };
                set_attribute(el, "class", Some(merged));
            }
            "style" => {
                let merged = match get_attribute_value(el, "style") {
                    Some(existing) if !existing.is_empty() => format!("{existing}; {value}"),
                    _ => value,
                };
                set_attribute(el, "style", Some(merged));
            }
            _ => {
                set_attribute(el, name, Some(value));
            }
        },
    }
}

fn get_attribute_value(el: &mrk::Element, name: &str) -> Option<String> {
    el.attributes
        .iter()
        .find(|a| a.key == name)
        .map(|a| match &a.attr {
            mrk::AttributeType::KeyValue(_, value) => value.to_string(),
            mrk::AttributeType::Bool => String::new(),
        })
}

fn set_attribute(el: &mut mrk::Element, name: &str, value: Option<String>) {
    remove_attribute(el, name);

    let attr = match value {
        Some(value) => mrk::Attribute::new(Cow::Owned(name.to_string())).value(value),
        None => mrk::Attribute::new(Cow::Owned(name.to_string())),
    };

    el.attributes.push(attr);
}

fn remove_attribute(el: &mut mrk::Element, name: &str) {
    el.attributes.retain(|a| a.key != name);
}

fn apply_island(nodes: &mut [mrk::Node], name: &str, props: &BTreeMap<String, Value>) {
    let json = Value::Map(props.clone()).to_json();

    for node in nodes {
        if let mrk::Node::Element(el) = node {
            set_attribute(el, "data-insular-island", Some(name.to_string()));
            set_attribute(el, "data-insular-props", Some(json.clone()));
        }
    }
}

fn apply_component_stamp(nodes: &mut [mrk::Node], tag: &str, scope_class: Option<&str>) {
    for node in nodes {
        if let mrk::Node::Element(el) = node {
            set_attribute(el, "data-insular-component", Some(tag.to_string()));
            if let Some(class) = scope_class {
                let merged = match get_attribute_value(el, "class") {
                    Some(existing) if !existing.is_empty() => format!("{existing} {class}"),
                    _ => class.to_string(),
                };
                set_attribute(el, "class", Some(merged));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value;
    use std::io::Write;

    fn render_string(source: &str) -> String {
        let template =
            crate::template::analyze::analyze(source, std::path::Path::new("page.html")).unwrap();
        render(&template, &BTreeMap::new(), &AnalyzedSlots::default())
    }

    fn render_with_props(source: &str, props: BTreeMap<String, Value>) -> String {
        let template =
            crate::template::analyze::analyze(source, std::path::Path::new("page.html")).unwrap();
        render(&template, &props, &AnalyzedSlots::default())
    }

    #[test]
    fn renders_static_html_unchanged() {
        assert_eq!(render_string("<p>hi</p>"), "<p>hi</p>");
    }

    #[test]
    fn escapes_text_interpolation() {
        let mut props = BTreeMap::new();
        props.insert("x".to_string(), Value::from("a < b & c"));
        assert_eq!(
            render_with_props("<p>{{ x }}</p>", props),
            "<p>a &lt; b &amp; c</p>"
        );
    }

    #[test]
    fn escapes_attribute_interpolation() {
        let mut props = BTreeMap::new();
        props.insert("x".to_string(), Value::from("\"quoted\""));
        assert_eq!(
            render_with_props("<p class=\"{{ x }}\"></p>", props),
            "<p class=\"&quot;quoted&quot;\"></p>"
        );
    }

    #[test]
    fn html_directive_emits_raw() {
        let mut props = BTreeMap::new();
        props.insert("fragment".to_string(), Value::from("<b>x</b>"));
        assert_eq!(
            render_with_props("<div :html=\"fragment\"></div>", props),
            "<div><b>x</b></div>"
        );
    }

    #[test]
    fn null_attribute_is_omitted() {
        let mut props = BTreeMap::new();
        props.insert("x".to_string(), Value::Null);
        assert_eq!(
            render_with_props("<p class=\"{{ x }}\"></p>", props),
            "<p></p>"
        );
    }

    #[test]
    fn false_boolean_attribute_is_omitted() {
        let mut props = BTreeMap::new();
        props.insert("disabled".to_string(), Value::Bool(false));
        assert_eq!(
            render_with_props("<button disabled=\"{{ disabled }}\"></button>", props),
            "<button></button>"
        );
    }

    #[test]
    fn true_boolean_attribute_is_bare() {
        let mut props = BTreeMap::new();
        props.insert("disabled".to_string(), Value::Bool(true));
        assert_eq!(
            render_with_props("<button disabled=\"{{ disabled }}\"></button>", props),
            "<button disabled></button>"
        );
    }

    #[test]
    fn each_on_component_call_passes_locals_to_slots() {
        let page = r#"<link rel="insular-import" href="./card.html">
<card :each="(user, i) in users" user="{{ user }}">
  <p>Member #{{ i }} {{ user.name }}</p>
  <template slot="footer"><a href="/users/{{ user.id }}">Profile</a></template>
</card>"#;
        let card = r#"<article class="card">
  <div class="card__body"><slot></slot></div>
  <footer><slot name="footer"></slot></footer>
</article>"#;

        let dir = std::env::temp_dir().join(format!("insular-each-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let page_path = dir.join("page.html");
        let card_path = dir.join("card.html");
        std::fs::write(&page_path, page).unwrap();
        std::fs::write(&card_path, card).unwrap();

        let mut props = BTreeMap::new();
        props.insert(
            "users".to_string(),
            value![
                [{ "id" => 7, "name" => "Ada" }, { "id" => 8, "name" => "Grace" }]
            ],
        );

        let template = crate::template::analyze::analyze(
            &std::fs::read_to_string(&page_path).unwrap(),
            &page_path,
        )
        .unwrap();
        let rendered = render(&template, &props, &AnalyzedSlots::default());
        eprintln!("RENDERED:\n{rendered}");
        assert!(
            rendered.contains("Member #0 Ada"),
            "missing first index/name: {rendered}"
        );
        assert!(
            rendered.contains("/users/7"),
            "missing first id link: {rendered}"
        );
        assert!(
            rendered.contains("Member #1 Grace"),
            "missing second index/name: {rendered}"
        );
        assert!(
            rendered.contains("/users/8"),
            "missing second id link: {rendered}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_repeats_element() {
        let template = crate::template::analyze::analyze(
            "<ul><li :each=\"item in items\">{{ item }}</li></ul>",
            std::path::Path::new("page.html"),
        )
        .unwrap();
        let props = value!({ "items" => ["a", "b", "c"] });
        let props = if let Value::Map(map) = props {
            map
        } else {
            BTreeMap::new()
        };
        let output = render(&template, &props, &AnalyzedSlots::default());
        assert_eq!(output, "<ul><li>a</li><li>b</li><li>c</li></ul>");
    }

    #[test]
    fn each_with_index() {
        let template = crate::template::analyze::analyze(
            "<p><span :each=\"(item, i) in items\">{{ i }}</span></p>",
            std::path::Path::new("page.html"),
        )
        .unwrap();
        let props = value!({ "items" => ["a", "b"] });
        let props = if let Value::Map(map) = props {
            map
        } else {
            BTreeMap::new()
        };
        let output = render(&template, &props, &AnalyzedSlots::default());
        assert_eq!(output, "<p><span>0</span><span>1</span></p>");
    }

    fn make_temp() -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};

        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let count = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();

        let dir = std::env::temp_dir().join(format!("insular-render-test-{nanos}-{count}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(dir: &std::path::Path, name: &str, content: &str) {
        let path = dir.join(name);
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(content.as_bytes()).unwrap();
    }

    #[test]
    fn component_renders_imported_content() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<article>{{ title }}</article>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card title=\"Hi\"></card>",
        );

        let template = crate::template::analyze::analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert_eq!(
            output,
            "<article data-insular-component=\"card\">Hi</article>"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_tag_renders_literally() {
        let template =
            crate::template::analyze::analyze("<card></card>", std::path::Path::new("page.html"))
                .unwrap();
        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert_eq!(output, "<card></card>");
    }

    #[test]
    fn default_slot_receives_caller_children() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<article><slot></slot></article>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card>Hello</card>",
        );

        let template = crate::template::analyze::analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert_eq!(
            output,
            "<article data-insular-component=\"card\">Hello</article>"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn named_slot_receives_template_fill() {
        let dir = make_temp();
        write_file(
            &dir,
            "card.html",
            "<article><slot></slot><footer><slot name=\"footer\"></slot></footer></article>",
        );
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card><template slot=\"footer\">Bye</template>Hello</card>",
        );

        let template = crate::template::analyze::analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert_eq!(
            output,
            "<article data-insular-component=\"card\">Hello<footer>Bye</footer></article>"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slot_fallback_renders_when_empty() {
        let dir = make_temp();
        write_file(
            &dir,
            "card.html",
            "<article><slot>Fallback</slot></article>",
        );
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card></card>",
        );

        let template = crate::template::analyze::analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert_eq!(
            output,
            "<article data-insular-component=\"card\">Fallback</article>"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn forwarded_class_merges_component_first() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<article class=\"base\"></article>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card class=\"extra\"></card>",
        );

        let template = crate::template::analyze::analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert_eq!(
            output,
            "<article class=\"base extra\" data-insular-component=\"card\"></article>"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_scope_class_is_added_to_root() {
        let dir = make_temp();
        write_file(&dir, "button.config.json", r#"{"css":{"scope":"local"}}"#);
        write_file(&dir, "button.html", "<button class=\"btn\">Hi</button>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./button.html\"><button></button>",
        );

        let template = crate::template::analyze::analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert!(output.contains("data-insular-component=\"button\""));
        assert!(output.contains("insular-component-scope-"));
        assert!(output.contains("class=\"btn insular-component-scope-"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn component_stamps_root_elements() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<article class=\"c\"></article>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card></card>",
        );

        let template = crate::template::analyze::analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert!(output.contains("data-insular-component=\"card\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn island_stamps_root_elements() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<article class=\"c\"></article>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card :island=\"user-card\" title=\"Hi\"></card>",
        );

        let template = crate::template::analyze::analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        eprintln!("{output}");
        assert!(output.contains("data-insular-island=\"user-card\""));
        assert!(output.contains("data-insular-props="));
        assert!(output.contains("title"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn if_else_chain_renders_correct_branch() {
        let template = crate::template::analyze::analyze(
            "<div><p :if=\"ok\">yes</p><p :else-if=\"maybe\">maybe</p><p :else>no</p></div>",
            std::path::Path::new("page.html"),
        )
        .unwrap();
        let props = value!({ "ok" => false, "maybe" => true });
        let props = if let Value::Map(map) = props {
            map
        } else {
            BTreeMap::new()
        };
        let output = render(&template, &props, &AnalyzedSlots::default());
        assert_eq!(output, "<div><p>maybe</p></div>");
    }

    #[test]
    fn salt_binding_renders_as_data_attribute_json() {
        let template = crate::template::analyze::analyze(
            r#"<button @click.prevent-default="toggle('.menu', 'open')">Menu</button>"#,
            std::path::Path::new("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert!(output.contains("data-insular-salt-click="));
        assert!(output.contains("prevent-default"));
        assert!(output.contains("toggle"));
        assert!(output.contains(".menu"));
        assert!(output.contains("open"));
    }

    #[test]
    fn salt_dotted_action_renders_with_hyphenated_name() {
        let template = crate::template::analyze::analyze(
            r#"<button @click="get.component('/card', '#slot')">Load</button>"#,
            std::path::Path::new("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert!(output.contains("data-insular-salt-click="));
        assert!(output.contains("get-component"));
        assert!(output.contains("/card"));
        assert!(output.contains("#slot"));
    }

    #[test]
    fn bridge_stream_renders_data_attribute() {
        let template = crate::template::analyze::analyze(
            r#"<div :bridge-stream="/events"></div>"#,
            std::path::Path::new("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert!(output.contains("data-insular-bridge-stream="));
        assert!(output.contains("/events"));
    }

    #[test]
    fn svg_preserves_camel_case_element_names() {
        let template = crate::template::analyze::analyze(
            r#"<svg viewBox="0 0 10 10"><clipPath id="clip"><rect x="0" y="0" width="10" height="10"/></clipPath></svg>"#,
            std::path::Path::new("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert_eq!(
            output,
            r#"<svg viewBox="0 0 10 10"><clipPath id="clip"><rect x="0" y="0" width="10" height="10"></clipPath></svg>"#
        );
    }

    #[test]
    fn svg_void_elements_auto_close_inside_svg() {
        let template = crate::template::analyze::analyze(
            r#"<svg viewBox="0 0 100 100"><circle cx="50" cy="50" r="40"><line x1="0" y1="0" x2="100" y2="100"></svg>"#,
            std::path::Path::new("page.html"),
        )
        .unwrap();

        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert_eq!(
            output,
            r#"<svg viewBox="0 0 100 100"><circle cx="50" cy="50" r="40"><line x1="0" y1="0" x2="100" y2="100"></svg>"#
        );
    }

    #[test]
    fn svg_component_renders_inside_svg() {
        let dir = make_temp();
        let icon_path = dir.join("icon.html");
        std::fs::write(
            &icon_path,
            r#"<svg viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="10"/></svg>"#,
        )
        .unwrap();

        let page = r#"<link rel="insular-import" href="./icon.html"><icon></icon>"#;
        let template = crate::template::analyze::analyze(page, &dir.join("page.html")).unwrap();
        let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
        assert_eq!(
            output,
            r#"<svg viewBox="0 0 24 24" fill="none" data-insular-component="icon"><circle cx="12" cy="12" r="10"></svg>"#
        );
    }
}
