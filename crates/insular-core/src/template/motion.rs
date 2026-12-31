//! Shared declarative motion prop normalization and deterministic SSR style.

use std::collections::BTreeMap;

use crate::Value;

/// The explicit import `href` for the built-in motion component.
pub const MOTION_IMPORT_HREF: &str = "insular:motion";

/// The default tag name of the built-in motion component.
pub const MOTION_TAG: &str = "motion";

/// Tags that are never valid motion targets because they are non-rendering,
/// document-level, or script execution surfaces.
const FORBIDDEN_MOTION_TAGS: &[&str] = &[
    "base", "body", "head", "html", "link", "meta", "noscript", "script", "slot", "style",
    "template", "title",
];

/// Canonical motion prop name for a template prop key.
///
/// HTML component attributes arrive with hyphens folded to underscores, while
/// TSX JSX attributes keep their camelCase spelling; both normalize to the
/// same config key.
pub fn canonical_prop_name(name: &str) -> Option<&'static str> {
    match name {
        "initial" => Some("initial"),
        "animate" => Some("animate"),
        "exit" => Some("exit"),
        "variants" => Some("variants"),
        "transition" => Some("transition"),
        "whileHover" | "while_hover" | "while-hover" => Some("whileHover"),
        "whileTap" | "while_tap" | "while-tap" => Some("whileTap"),
        "whileFocus" | "while_focus" | "while-focus" => Some("whileFocus"),
        "whileDrag" | "while_drag" | "while-drag" => Some("whileDrag"),
        "drag" => Some("drag"),
        "layout" => Some("layout"),
        "scroll" => Some("scroll"),
        _ => None,
    }
}

/// Whether a template prop names a deferred motion slice.
///
/// Drag, layout/FLIP and scroll-linked motion are documented follow-up slices
/// and are diagnosed instead of silently ignored.
pub fn is_deferred_prop(name: &str) -> bool {
    matches!(
        canonical_prop_name(name),
        Some("whileDrag" | "drag" | "layout" | "scroll")
    )
}

/// Extract the motion config map from resolved component props.
///
/// Null and boolean-false values are omitted so a missing or disabled prop is
/// absent from the serialized config, matching the JS runtime builder.
pub fn extract_config(props: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    let mut config = BTreeMap::new();

    for (name, value) in props {
        let Some(canonical) = canonical_prop_name(name) else {
            continue;
        };

        if matches!(value, Value::Null | Value::Bool(false)) {
            continue;
        }

        config.insert(canonical.to_string(), value.clone());
    }

    config
}

/// Serialize a motion config map deterministically for `data-insular-motion`.
pub fn config_json(config: &BTreeMap<String, Value>) -> String {
    Value::Map(config.clone()).to_json()
}

/// Resolve the target HTML tag from the `as` prop, defaulting to `div`.
///
/// Only standard lowercase HTML tags that are not document-level or script
/// surfaces are accepted; anything else falls back to `div`.
pub fn target_tag(props: &BTreeMap<String, Value>) -> String {
    let Some(Value::Str(raw)) = props.get("as") else {
        return "div".to_string();
    };
    let tag = raw.trim().to_ascii_lowercase();

    if is_valid_motion_tag(&tag) {
        tag
    } else {
        "div".to_string()
    }
}

/// Whether `tag` is a safe lowercase HTML tag name for a motion root.
///
/// Standard and custom element names are accepted as long as they are
/// lowercase ASCII letters, digits, or hyphens and are not document-level or
/// script execution surfaces.
pub fn is_valid_motion_tag(tag: &str) -> bool {
    let mut chars = tag.chars();
    let Some(first) = chars.next() else {
        return false;
    };

    if !first.is_ascii_lowercase() {
        return false;
    }

    if !chars.all(|character| {
        character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
    }) {
        return false;
    }

    !FORBIDDEN_MOTION_TAGS.contains(&tag)
}

/// Whether `name` is an attribute forwarded onto the target motion element.
///
/// Matches the client `motionVNode` builder and the component-forwarding rule:
/// only `class`, `id`, `style`, `data-*`, and `aria-*` reach the DOM. `key` is
/// VNode metadata rather than an attribute, and other names are rejected at
/// analysis time.
pub fn is_forwarded_attr(name: &str) -> bool {
    name == "class"
        || name == "id"
        || name == "style"
        || name.starts_with("data-")
        || name.starts_with("aria-")
}

/// Resolve a values target from a config key.
///
/// A map is used directly; a string selects a named entry in `variants`.
pub fn resolve_values<'a>(
    config: &'a BTreeMap<String, Value>,
    key: &str,
) -> Option<&'a BTreeMap<String, Value>> {
    resolve_value_target(config, config.get(key)?)
}

fn resolve_value_target<'a>(
    config: &'a BTreeMap<String, Value>,
    value: &'a Value,
) -> Option<&'a BTreeMap<String, Value>> {
    match value {
        Value::Map(map) => Some(map),
        Value::Str(name) => match config.get("variants") {
            Some(Value::Map(variants)) => match variants.get(name.as_ref()) {
                Some(Value::Map(map)) => Some(map),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

/// Build the deterministic inline style for initial values, if any.
pub fn initial_style(config: &BTreeMap<String, Value>) -> Option<String> {
    let values = resolve_values(config, "initial")?;
    style_string(values)
}

/// Build the deterministic inline style from a motion values map.
///
/// Supported values are `opacity` and the transform fields `x`, `y`, `scale`,
/// `scaleX`, `scaleY`, and `rotate` (x/y in px, rotate in degrees). The output
/// order is `opacity`, then `transform` parts in a fixed order.
pub fn style_string(values: &BTreeMap<String, Value>) -> Option<String> {
    let mut declarations = Vec::new();

    if let Some(opacity) = number_value(values.get("opacity")) {
        declarations.push(format!("opacity:{}", format_number(opacity)));
    }

    let mut transforms = Vec::new();

    if let Some(x) = number_value(values.get("x")) {
        transforms.push(format!("translateX({}px)", format_number(x)));
    }

    if let Some(y) = number_value(values.get("y")) {
        transforms.push(format!("translateY({}px)", format_number(y)));
    }

    if let Some(scale) = number_value(values.get("scale")) {
        transforms.push(format!("scale({})", format_number(scale)));
    }

    if let Some(scale_x) = number_value(values.get("scaleX")) {
        transforms.push(format!("scaleX({})", format_number(scale_x)));
    }

    if let Some(scale_y) = number_value(values.get("scaleY")) {
        transforms.push(format!("scaleY({})", format_number(scale_y)));
    }

    if let Some(rotate) = number_value(values.get("rotate")) {
        transforms.push(format!("rotate({}deg)", format_number(rotate)));
    }

    if !transforms.is_empty() {
        declarations.push(format!("transform:{}", transforms.join(" ")));
    }

    if declarations.is_empty() {
        None
    } else {
        Some(declarations.join(";"))
    }
}

/// Render a resolved motion component into its `mrk` element node.
///
/// `forwarded` contains resolved forwarded attributes in source order; `None`
/// omits an attribute. The output attribute order (motion config, merged
/// style, then remaining forwarded attributes) is shared by the interpreter
/// and generated builders so their output stays byte-identical.
pub fn render_element(
    component_props: &BTreeMap<String, Value>,
    children: Vec<mrk::Node>,
    forwarded: &[(&str, Option<mrk::Attribute>)],
) -> mrk::Node {
    let tag = target_tag(component_props);
    let config = extract_config(component_props);
    let mut attributes = Vec::new();

    if !config.is_empty() {
        attributes.push(mrk::attr("data-insular-motion").value(config_json(&config)));
    }

    let style = merged_style(&config, forwarded);

    if let Some(style) = style {
        attributes.push(mrk::attr("style").value(style));
    }

    let mut element = mrk::Element::new(tag.clone()).append_attrs(attributes);

    for (name, attribute) in forwarded {
        if !is_forwarded_attr(name) {
            continue;
        }

        if *name == "style" {
            continue;
        }

        match attribute {
            Some(attribute) => apply_forwarded_attribute(&mut element, attribute),
            None => {
                element
                    .attributes
                    .retain(|existing| existing.key.as_str() != *name);
            }
        }
    }

    if !VOID_TAGS.contains(&tag.as_str()) {
        element.children = children;
    }

    mrk::Node::Element(element)
}

fn merged_style(
    config: &BTreeMap<String, Value>,
    forwarded: &[(&str, Option<mrk::Attribute>)],
) -> Option<String> {
    let mut style = initial_style(config);

    for (name, attribute) in forwarded {
        if *name != "style" {
            continue;
        }

        let Some(attribute) = attribute else {
            style = None;
            continue;
        };

        match &attribute.attr {
            mrk::AttributeType::Bool => style = Some(String::new()),
            mrk::AttributeType::KeyValue(value) => {
                let text = value.as_ref();
                style = Some(match style.take() {
                    Some(existing) if !existing.is_empty() => format!("{existing}; {text}"),
                    _ => text.to_string(),
                });
            }
        }
    }

    style
}

fn apply_forwarded_attribute(element: &mut mrk::Element, attribute: &mrk::Attribute) {
    let name = attribute.key.as_str().to_string();
    let value = match &attribute.attr {
        mrk::AttributeType::Bool => None,
        mrk::AttributeType::KeyValue(value) => Some(value.to_string()),
    };

    if name == "class" {
        let merged = match (element_value(element, "class"), value) {
            (Some(existing), Some(value)) if !existing.is_empty() => {
                Some(format!("{existing} {value}"))
            }
            (_, Some(value)) => Some(value),
            (existing, None) => existing,
        };

        set_element_attribute(element, &name, merged);
        return;
    }

    set_element_attribute(element, &name, value);
}

fn element_value(element: &mrk::Element, name: &str) -> Option<String> {
    element
        .attributes
        .iter()
        .find(|attribute| attribute.key.as_str() == name)
        .map(|attribute| match &attribute.attr {
            mrk::AttributeType::KeyValue(value) => value.to_string(),
            mrk::AttributeType::Bool => String::new(),
        })
}

fn set_element_attribute(element: &mut mrk::Element, name: &str, value: Option<String>) {
    element
        .attributes
        .retain(|attribute| attribute.key.as_str() != name);

    let attribute = match value {
        Some(value) => mrk::Attribute::new(std::borrow::Cow::Owned(name.to_string())).value(value),
        None => mrk::Attribute::new(std::borrow::Cow::Owned(name.to_string())),
    };
    element.attributes.push(attribute);
}

const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

fn number_value(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Int(number)) => Some(*number as f64),
        Some(Value::Float(number)) if number.is_finite() => Some(*number),
        _ => None,
    }
}

pub(crate) fn format_number(number: f64) -> String {
    if number == 0.0 {
        "0".to_string()
    } else {
        format!("{number}")
    }
}
