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

/// Lowercase SVG element tags accepted as motion targets.
///
/// `as` is normalized to lowercase, so camelCase SVG elements (`clipPath`,
/// `linearGradient`) are authored as literal children of an `as="svg"` motion
/// element instead of as the motion target itself.
const SVG_MOTION_TAGS: &[&str] = &[
    "svg", "g", "path", "circle", "ellipse", "line", "polyline", "polygon", "rect", "text",
    "tspan", "use", "defs", "symbol", "mask", "pattern", "marker", "desc", "filter", "switch",
    "view", "metadata",
];

/// SVG geometry tags that support normalized `pathLength` stroke drawing.
const SVG_MOTION_SHAPE_TAGS: &[&str] = &[
    "path", "circle", "ellipse", "line", "polyline", "polygon", "rect",
];

/// SVG geometry and presentation attributes forwarded onto an SVG motion target.
const SVG_MOTION_ATTRS: &[&str] = &[
    "d",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "width",
    "height",
    "points",
    "viewBox",
    "pathLength",
    "preserveAspectRatio",
    "xmlns",
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-opacity",
    "vector-effect",
    "clip-path",
    "clip-rule",
    "mask",
    "filter",
    "marker-start",
    "marker-mid",
    "marker-end",
    "role",
    "focusable",
    "tabindex",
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
        "pathDraw" | "path_draw" | "path-draw" => Some("pathDraw"),
        "pathFollow" | "path_follow" | "path-follow" => Some("pathFollow"),
        "pathMorph" | "path_morph" | "path-morph" => Some("pathMorph"),
        _ => None,
    }
}

/// Whether a template prop names a deferred motion slice.
///
/// Drag, layout/FLIP, scroll-linked motion and path morphing are documented
/// follow-up slices and are diagnosed instead of silently ignored.
pub fn is_deferred_prop(name: &str) -> bool {
    matches!(
        canonical_prop_name(name),
        Some("whileDrag" | "drag" | "layout" | "scroll" | "pathMorph")
    )
}

/// Whether `tag` is a lowercase SVG element accepted as a motion target.
pub fn is_svg_motion_tag(tag: &str) -> bool {
    SVG_MOTION_TAGS.contains(&tag)
}

/// Whether `tag` is an SVG geometry shape that supports path drawing.
pub fn is_svg_motion_shape_tag(tag: &str) -> bool {
    SVG_MOTION_SHAPE_TAGS.contains(&tag)
}

/// Whether `name` is an SVG attribute forwarded onto an SVG motion target.
pub fn is_svg_motion_attr(name: &str) -> bool {
    SVG_MOTION_ATTRS.contains(&name)
}

/// Whether `name` is forwarded onto a motion element with the given target tag.
pub fn is_forwarded_motion_attr(name: &str, tag: &str) -> bool {
    is_forwarded_attr(name) || (is_svg_motion_tag(tag) && is_svg_motion_attr(name))
}

/// Whether `path` is safe, deterministic SVG path data for CSS `path()`.
///
/// The check requires an `M`/`m` start, at least one digit, and only SVG path
/// command letters, numbers, exponents, separators and ASCII whitespace. It
/// deliberately rejects quotes, parentheses, semicolons and backslashes so a
/// path string cannot escape the inline `offset-path:path('…')` declaration.
pub fn is_valid_svg_path_data(path: &str) -> bool {
    let trimmed = path.trim();
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return false;
    };

    if !matches!(first, 'M' | 'm') {
        return false;
    }

    let mut has_digit = false;

    for character in trimmed.chars() {
        if character.is_ascii_digit() {
            has_digit = true;
        }

        let command = matches!(
            character,
            'M' | 'm'
                | 'Z'
                | 'z'
                | 'L'
                | 'l'
                | 'H'
                | 'h'
                | 'V'
                | 'v'
                | 'C'
                | 'c'
                | 'S'
                | 's'
                | 'Q'
                | 'q'
                | 'T'
                | 't'
                | 'A'
                | 'a'
        );
        let numeric =
            character.is_ascii_digit() || matches!(character, '.' | ',' | '-' | '+' | 'e' | 'E');

        if !(command || numeric || character.is_ascii_whitespace()) {
            return false;
        }
    }

    has_digit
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

/// How initial motion declarations are delivered to the browser.
///
/// The default is [`MotionStyleMode::Stylesheet`], which emits a
/// `data-insular-motion-style` id and a generated per-page stylesheet rule.
/// [`MotionStyleMode::Inline`] keeps the legacy inline `style` attribute as an
/// explicit CSS-05 exception.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MotionStyleMode {
    /// Emit a hashed `data-insular-motion-style` id and generated CSS rule.
    #[default]
    Stylesheet,

    /// Merge initial declarations into the element's inline `style` attribute.
    Inline,
}

/// Build the deterministic declaration list for initial values and path presets.
///
/// Declaration order is initial `opacity`/`transform`, then the draw preset
/// custom property (`--insular-motion-dash-to`), then the follow preset
/// `offset-path`, initial `offset-distance`, and final
/// `--insular-motion-path-to` custom property. The client `motionVNode` builder
/// emits the same declarations in the same order for hydration parity.
pub fn motion_declarations(config: &BTreeMap<String, Value>, tag: &str) -> Vec<String> {
    let mut declarations = Vec::new();

    if let Some(initial) = initial_style(config) {
        declarations.push(initial);
    }

    if is_svg_motion_shape_tag(tag)
        && let Some(draw) = parse_path_draw(config)
    {
        declarations.push(format!(
            "--insular-motion-dash-to:{}",
            format_number(1.0 - draw.to)
        ));
    }

    if let Some(follow) = parse_path_follow(config) {
        declarations.push(format!("offset-path:path('{}')", follow.path));
        declarations.push(format!(
            "offset-distance:{}%",
            format_number(follow.from * 100.0)
        ));
        declarations.push(format!(
            "--insular-motion-path-to:{}%",
            format_number(follow.to * 100.0)
        ));
    }

    declarations
}

/// Build the deterministic declaration block for initial values and path presets.
///
/// Returns declarations joined by `;` in the same fixed order as
/// [`motion_declarations`], or `None` when the config produces no declarations.
pub fn motion_style(config: &BTreeMap<String, Value>, tag: &str) -> Option<String> {
    let declarations = motion_declarations(config, tag);

    if declarations.is_empty() {
        None
    } else {
        Some(declarations.join(";"))
    }
}

/// Compute the stable short id for a motion declaration block.
///
/// The id is the lowercase 16-hex-digit FNV-1a 64 hash of the declaration
/// block. The client `motionVNode` builder uses the identical hash so the
/// `data-insular-motion-style` attribute matches during hydration.
pub fn motion_style_id(declarations: &str) -> String {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let mut state = OFFSET_BASIS;

    for byte in declarations.as_bytes() {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(PRIME);
    }

    format!("{state:016x}")
}

#[derive(Debug, Clone, PartialEq)]
struct PathDraw {
    from: f64,
    to: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct PathFollow {
    path: String,
    from: f64,
    to: f64,
}

fn path_range(values: &BTreeMap<String, Value>) -> Option<(f64, f64)> {
    let from = match values.get("from") {
        Some(value) => number_value(Some(value))?,
        None => 0.0,
    };
    let to = match values.get("to") {
        Some(value) => number_value(Some(value))?,
        None => 1.0,
    };

    if (0.0..=1.0).contains(&from) && (0.0..=1.0).contains(&to) {
        Some((from, to))
    } else {
        None
    }
}

fn parse_path_draw(config: &BTreeMap<String, Value>) -> Option<PathDraw> {
    let values = resolve_values(config, "pathDraw")?;
    let (from, to) = path_range(values)?;

    Some(PathDraw { from, to })
}

fn parse_path_follow(config: &BTreeMap<String, Value>) -> Option<PathFollow> {
    let values = resolve_values(config, "pathFollow")?;
    let Some(Value::Str(raw)) = values.get("path") else {
        return None;
    };
    let path = raw.trim();

    if !is_valid_svg_path_data(path) {
        return None;
    }

    let (from, to) = path_range(values)?;

    Some(PathFollow {
        path: path.to_string(),
        from,
        to,
    })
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
/// Uses the default [`MotionStyleMode::Stylesheet`] delivery mode. `forwarded`
/// contains resolved forwarded attributes in source order; `None` omits an
/// attribute. The output attribute order (motion config, style delivery
/// attribute(s), then remaining forwarded attributes) is shared by the
/// interpreter and generated builders so their output stays byte-identical.
pub fn render_element(
    component_props: &BTreeMap<String, Value>,
    children: Vec<mrk::Node>,
    forwarded: &[(&str, Option<mrk::Attribute>)],
) -> mrk::Node {
    render_element_with_mode(
        component_props,
        children,
        forwarded,
        MotionStyleMode::Stylesheet,
    )
}

/// Render a resolved motion component using an explicit style delivery mode.
///
/// In [`MotionStyleMode::Inline`] the initial declarations merge into the
/// element's `style` attribute before any caller style. In
/// [`MotionStyleMode::Stylesheet`] the element carries a
/// `data-insular-motion-style` id and the caller's `style` is emitted
/// untouched.
pub fn render_element_with_mode(
    component_props: &BTreeMap<String, Value>,
    children: Vec<mrk::Node>,
    forwarded: &[(&str, Option<mrk::Attribute>)],
    mode: MotionStyleMode,
) -> mrk::Node {
    let tag = target_tag(component_props);
    let config = extract_config(component_props);
    let motion_style = motion_style(&config, &tag);
    let mut attributes = Vec::new();

    if !config.is_empty() {
        attributes.push(mrk::attr("data-insular-motion").value(config_json(&config)));
    }

    match mode {
        MotionStyleMode::Inline => {
            if let Some(style) = merged_style(motion_style, forwarded) {
                attributes.push(mrk::attr("style").value(style));
            }
        }
        MotionStyleMode::Stylesheet => {
            if let Some(style) = &motion_style {
                attributes
                    .push(mrk::attr("data-insular-motion-style").value(motion_style_id(style)));
            }

            if let Some(style) = merged_style(None, forwarded) {
                attributes.push(mrk::attr("style").value(style));
            }
        }
    }

    let mut element = mrk::Element::new(tag.clone()).append_attrs(attributes);

    for (name, attribute) in forwarded {
        if !is_forwarded_motion_attr(name, &tag) {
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

    apply_path_preset_attributes(&mut element, &tag, &config);

    if !VOID_TAGS.contains(&tag.as_str()) {
        element.children = children;
    }

    mrk::Node::Element(element)
}

fn apply_path_preset_attributes(
    element: &mut mrk::Element,
    tag: &str,
    config: &BTreeMap<String, Value>,
) {
    if is_svg_motion_shape_tag(tag)
        && let Some(draw) = parse_path_draw(config)
    {
        set_element_attribute(element, "data-insular-motion-draw", Some(String::new()));
        set_element_attribute(element, "pathLength", Some("1".to_string()));
        set_element_attribute(element, "stroke-dasharray", Some("1".to_string()));
        set_element_attribute(
            element,
            "stroke-dashoffset",
            Some(format_number(1.0 - draw.from)),
        );
    }

    if parse_path_follow(config).is_some() {
        set_element_attribute(element, "data-insular-motion-follow", Some(String::new()));
    }
}

fn merged_style(
    base: Option<String>,
    forwarded: &[(&str, Option<mrk::Attribute>)],
) -> Option<String> {
    let mut style = base;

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
