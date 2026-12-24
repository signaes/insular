use super::*;

/// Recursively collect island component definitions from a template.
///
/// The returned map keys are the island names assigned via `:island="name"`.
/// Definitions are shared via `Rc` because the same island can be referenced
/// from multiple call sites.
pub fn collect_island_defs(template: &Template) -> BTreeMap<String, Rc<ComponentDef>> {
    let mut out = BTreeMap::new();
    collect_island_defs_from_template(template, &mut out);
    out
}

fn collect_island_defs_from_template(
    template: &Template,
    out: &mut BTreeMap<String, Rc<ComponentDef>>,
) {
    for root in &template.roots {
        collect_island_defs_from_node(root, out);
    }
}

fn collect_island_defs_from_node(node: &Node, out: &mut BTreeMap<String, Rc<ComponentDef>>) {
    match node {
        Node::Element(el) => {
            for child in &el.children {
                collect_island_defs_from_node(child, out);
            }
        }
        Node::Component(call) => {
            if let Some(name) = &call.island {
                out.insert(name.clone(), call.def.clone());
            }
            collect_island_defs_from_template(&call.def.template, out);

            for child in &call.default_slot {
                collect_island_defs_from_node(child, out);
            }

            for children in call.named_slots.values() {
                for child in children {
                    collect_island_defs_from_node(child, out);
                }
            }
        }
        _ => {}
    }
}
