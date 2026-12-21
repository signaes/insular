use super::*;

/// Apply forwarded attributes to every root element of a node list.
pub fn apply_forwarded(
    nodes: &mut [Node],
    forwarded: &[InsularAttribute],
    props: &Props,
    locals: &Props,
) {
    for node in nodes {
        let Node::Element(el) = node else {
            continue;
        };

        for attr in forwarded {
            match render_attribute(&attr.name, &attr.value, props, locals) {
                Some(mrk_attr) => apply_forwarded_value(el, mrk_attr),
                None => remove_attribute(el, &attr.name),
            }
        }
    }
}

fn apply_forwarded_value(el: &mut Element, attr: Attribute) {
    let name = attr.key.as_str().to_string();

    match attr.attr {
        AttributeType::Bool => {
            set_attribute(el, &name, None);
        }
        AttributeType::KeyValue(value) => {
            if name == "class" {
                let merged = match get_attribute_value(el, "class") {
                    Some(existing) if !existing.is_empty() => format!("{existing} {value}"),
                    _ => value.to_string(),
                };
                set_attribute(el, &name, Some(merged));
            } else if name == "style" {
                let merged = match get_attribute_value(el, "style") {
                    Some(existing) if !existing.is_empty() => format!("{existing}; {value}"),
                    _ => value.to_string(),
                };
                set_attribute(el, &name, Some(merged));
            } else {
                set_attribute(el, &name, Some(value.to_string()));
            }
        }
    }
}

fn get_attribute_value(el: &Element, name: &str) -> Option<String> {
    el.attributes
        .iter()
        .find(|a| a.key.as_str() == name)
        .map(|a| match &a.attr {
            AttributeType::KeyValue(value) => value.to_string(),
            AttributeType::Bool => String::new(),
        })
}

fn set_attribute(el: &mut Element, name: &str, value: Option<String>) {
    remove_attribute(el, name);

    let attr = match value {
        Some(value) => Attribute::new(Cow::Owned(name.to_string())).value(value),
        None => Attribute::new(Cow::Owned(name.to_string())),
    };
    el.attributes.push(attr);
}

fn remove_attribute(el: &mut Element, name: &str) {
    el.attributes.retain(|a| a.key.as_str() != name);
}

/// Stamp island attributes on every root element of a node list.
pub fn apply_island(nodes: &mut [Node], name: &str, props: &Props) {
    let json = Value::Map(props.clone()).to_json();

    for node in nodes {
        if let Node::Element(el) = node {
            set_attribute(el, "data-insular-island", Some(name.to_string()));
            set_attribute(el, "data-insular-props", Some(json.clone()));
        }
    }
}

/// Stamp a component identifier and optional scope class on every root
/// element of a node list.
pub fn apply_component_stamp(nodes: &mut [Node], tag: &str, scope_class: Option<&str>) {
    for node in nodes {
        let Node::Element(el) = node else {
            continue;
        };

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
