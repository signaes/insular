use super::*;

/// Scan rendered HTML for `data-insular-island="name"` attributes.
pub fn collect_island_names(html: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let prefix = "data-insular-island=\"";
    let mut start = 0;

    while let Some(pos) = html[start..].find(prefix) {
        let value_start = start + pos + prefix.len();

        if let Some(end) = html[value_start..].find('"') {
            let name = &html[value_start..value_start + end];
            names.insert(name.to_string());
            start = value_start + end + 1;
        } else {
            start = value_start;
        }
    }

    names
}

/// Collect island names from a rendered `mrk::Node` tree.
pub fn collect_island_names_from_nodes(nodes: &[mrk::Node]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();

    for node in nodes {
        collect_island_names_from_node(node, &mut names);
    }
    names
}

fn collect_island_names_from_node(node: &mrk::Node, names: &mut BTreeSet<String>) {
    let mrk::Node::Element(el) = node else {
        return;
    };

    for attr in &el.attributes {
        if let Some(value) = island_name_value(attr) {
            names.insert(value.to_string());
        }
    }

    for child in &el.children {
        collect_island_names_from_node(child, names);
    }
}

fn island_name_value(attr: &mrk::Attribute) -> Option<&str> {
    if attr.key.as_str() != "data-insular-island" {
        return None;
    }

    let mrk::AttributeType::KeyValue(value) = &attr.attr else {
        return None;
    };

    Some(value.as_ref())
}
