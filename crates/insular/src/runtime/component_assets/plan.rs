use super::*;
use insular_core::Template as ParsedTemplate;

/// A regular component CSS asset required by a template.
#[derive(Debug, Clone)]
pub struct ComponentCssAsset {
    /// Component definition that owns the `.css` sibling.
    pub def: Rc<ComponentDef>,

    /// Path to the `.css` source file on disk.
    pub source: PathBuf,

    /// Logical URL served for this asset: `/components/<stem>.css`.
    pub logical_url: String,
}

/// A regular component JavaScript asset required by a template.
#[derive(Debug, Clone)]
pub struct ComponentJsAsset {
    /// Component definition that owns the `.ts` or `.js` sibling.
    pub def: Rc<ComponentDef>,

    /// JavaScript sibling source. `.ts` is preferred over `.js` and is
    /// emitted as a `.js` asset.
    pub sibling: SiblingJs,

    /// Logical URL served for this asset: `/components/<stem>.js`.
    pub logical_url: String,
}

/// Regular component client assets required by a template or page.
///
/// Both maps are keyed by the asset stem relative to the components root,
/// for example `"about/team"`.
#[derive(Debug, Clone, Default)]
pub struct ComponentAssetPlan {
    /// CSS assets keyed by asset stem.
    pub css: BTreeMap<String, ComponentCssAsset>,

    /// JavaScript assets keyed by asset stem.
    pub js: BTreeMap<String, ComponentJsAsset>,
}

/// Logical URL for a component CSS asset stem: `/components/<stem>.css`.
pub fn component_css_url(stem: &str) -> String {
    format!("/components/{stem}.css")
}

/// Logical URL for a component JavaScript asset stem: `/components/<stem>.js`.
///
/// A `.ts` sibling is emitted under this same `.js` logical URL.
pub fn component_js_url(stem: &str) -> String {
    format!("/components/{stem}.js")
}

/// Resolve regular component assets from already-collected component defs.
///
/// Components also used as islands are excluded because island assets link
/// their own siblings. `.ts` is preferred over `.js`, and CSS and JavaScript
/// are returned separately.
pub fn resolve_component_assets(
    island_defs: &BTreeMap<String, Rc<ComponentDef>>,
    regular_defs: &BTreeMap<String, Rc<ComponentDef>>,
    components_root: &Path,
) -> ComponentAssetPlan {
    let island_paths: BTreeSet<&Path> = island_defs.values().map(|d| d.path.as_path()).collect();
    let mut plan = ComponentAssetPlan::default();

    for def in regular_defs.values() {
        if island_paths.contains(def.path.as_path()) {
            continue;
        }

        let stem = asset_stem(def, components_root);
        let (css_source, js_sibling) = sibling_assets(def);

        if let Some(source) = css_source {
            plan.css.insert(
                stem.clone(),
                ComponentCssAsset {
                    def: def.clone(),
                    source,
                    logical_url: component_css_url(&stem),
                },
            );
        }

        if let Some(sibling) = js_sibling {
            plan.js.insert(
                stem.clone(),
                ComponentJsAsset {
                    def: def.clone(),
                    sibling,
                    logical_url: component_js_url(&stem),
                },
            );
        }
    }

    plan
}

/// Plan regular component client assets for a parsed template.
///
/// Walks the template and its nested component definitions and slot content.
/// `components_root` is the `components/` directory used to derive asset
/// stems. Returned assets carry their logical URL under `/components/`.
pub fn plan_template_assets(
    template: &ParsedTemplate,
    components_root: &Path,
) -> ComponentAssetPlan {
    let (island_defs, regular_defs) = collect_component_defs(template.analyzed());
    resolve_component_assets(&island_defs, &regular_defs, components_root)
}

/// Plan regular component client assets for a page template and optional layout.
///
/// The page and layout component usages are merged before island exclusion,
/// matching the static build.
pub fn plan_page_assets(
    page: &ParsedTemplate,
    layout: Option<&ParsedTemplate>,
    components_root: &Path,
) -> ComponentAssetPlan {
    let (mut island_defs, mut regular_defs) = collect_component_defs(page.analyzed());

    if let Some(layout) = layout {
        let (layout_islands, layout_regular) = collect_component_defs(layout.analyzed());
        island_defs.extend(layout_islands);
        regular_defs.extend(layout_regular);
    }

    resolve_component_assets(&island_defs, &regular_defs, components_root)
}
