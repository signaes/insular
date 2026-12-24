use super::*;

/// Collect component definitions used on a template, separated by usage kind.
///
/// The first returned map contains island usages keyed by the `:island` name.
/// The second map contains regular (non-island) usages keyed by component tag.
/// Both maps are populated recursively through nested component templates.
pub fn collect_component_defs(
    template: &Template,
) -> (
    BTreeMap<String, Rc<ComponentDef>>,
    BTreeMap<String, Rc<ComponentDef>>,
) {
    let mut island_defs = BTreeMap::new();
    let mut regular_defs = BTreeMap::new();
    let mut visited = BTreeSet::new();
    collect_from_template(template, &mut island_defs, &mut regular_defs, &mut visited);
    (island_defs, regular_defs)
}

fn collect_from_template(
    template: &Template,
    island_defs: &mut BTreeMap<String, Rc<ComponentDef>>,
    regular_defs: &mut BTreeMap<String, Rc<ComponentDef>>,
    visited: &mut BTreeSet<PathBuf>,
) {
    for root in &template.roots {
        collect_from_node(root, island_defs, regular_defs, visited);
    }
}

fn collect_from_node(
    node: &Node,
    island_defs: &mut BTreeMap<String, Rc<ComponentDef>>,
    regular_defs: &mut BTreeMap<String, Rc<ComponentDef>>,
    visited: &mut BTreeSet<PathBuf>,
) {
    match node {
        Node::Element(el) => {
            for child in &el.children {
                collect_from_node(child, island_defs, regular_defs, visited);
            }
        }
        Node::Component(call) => {
            if let Some(name) = &call.island {
                island_defs.insert(name.clone(), call.def.clone());
            } else {
                regular_defs.insert(call.def.tag.clone(), call.def.clone());
            }

            if visited.insert(call.def.path.clone()) {
                collect_from_template(&call.def.template, island_defs, regular_defs, visited);
            }

            for child in &call.default_slot {
                collect_from_node(child, island_defs, regular_defs, visited);
            }

            for children in call.named_slots.values() {
                for child in children {
                    collect_from_node(child, island_defs, regular_defs, visited);
                }
            }
        }
        _ => {}
    }
}

/// Resolve the sibling `.css` and `.js`/`.ts` files for a component definition.
///
/// If both `.ts` and `.js` siblings exist, `.ts` is preferred and a warning is
/// printed to stderr. The emitted artifact is always a `.js` file.
pub fn sibling_assets(def: &ComponentDef) -> (Option<PathBuf>, Option<SiblingJs>) {
    let css = def.path.with_extension("css");
    let ts = def.path.with_extension("ts");
    let js = def.path.with_extension("js");

    let js_asset = if ts.is_file() {
        warn_if_js_exists(&ts, &js);
        Some(SiblingJs::TypeScript(ts))
    } else if js.is_file() {
        Some(SiblingJs::JavaScript(js))
    } else {
        None
    };

    (if css.is_file() { Some(css) } else { None }, js_asset)
}

fn warn_if_js_exists(ts: &Path, js: &Path) {
    if js.is_file() {
        eprintln!(
            "warning: both `{}` and `{}` exist; using TypeScript",
            ts.display(),
            js.display()
        );
    }
}
