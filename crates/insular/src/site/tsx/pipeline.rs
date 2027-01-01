//! Batch compilation of discovered TSX components into build artifacts.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::TsxError;
use super::lower::lower_tsx;
use super::manifest::{TsxEventSpec, discover_tsx_components, manifest_json};
use super::template::lower_template;

/// Whether a `.tsx` source lives under a versioned component's `dist/v*` tree.
pub(crate) fn is_versioned_tsx_source(components_root: &Path, source: &Path) -> bool {
    let relative = source.strip_prefix(components_root).unwrap_or(source);
    let parts: Vec<_> = relative
        .components()
        .filter_map(|component| component.as_os_str().to_str())
        .collect();
    parts
        .windows(2)
        .any(|pair| pair[0].eq_ignore_ascii_case("dist") && is_version_dir(pair[1]))
}

fn is_version_dir(name: &str) -> bool {
    name.len() > 1
        && name.starts_with('v')
        && name[1..]
            .chars()
            .all(|character| character.is_ascii_digit() || character == '.')
}

/// One TSX component compiled to lowered JavaScript and a static manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledComponent {
    /// Source `.tsx` path.
    pub source: PathBuf,
    /// Deterministic source label relative to the components root.
    pub relative_source: String,
    /// Lowered ESM JavaScript.
    pub js: String,
    /// Lowered Insular HTML template for server rendering.
    pub template: String,
    /// Salt and bridge client feature usage detected in the template.
    pub usage: crate::runtime::salt_assets::SaltUsage,
    /// Motion feature usage detected in the template.
    pub motion: crate::runtime::motion_assets::MotionUsage,
    /// TypeScript literal types for imported JSON files.
    pub json_imports: Vec<(String, String)>,
    /// Component manifest extracted from the source.
    pub manifest: super::TsxComponentManifest,
}

/// Compile every `.tsx` component in `dir` into lowered JS and manifests.
///
/// Relative imports are bounded to `dir`; use
/// [`compile_components_in_site`] when the site root is wider than the
/// components directory.
pub fn compile_components(dir: &Path) -> Result<Vec<CompiledComponent>, TsxError> {
    compile_components_in_site(dir, dir)
}

/// Compile every `.tsx` component in `dir`, bounding relative imports to
/// `site_root`.
pub(crate) fn compile_components_in_site(
    dir: &Path,
    site_root: &Path,
) -> Result<Vec<CompiledComponent>, TsxError> {
    let discovered = discover_tsx_components(dir)?;
    let mut names = BTreeSet::new();
    let mut lowered = Vec::with_capacity(discovered.len());

    for component in discovered {
        let versioned = is_versioned_tsx_source(dir, &component.source);

        if !versioned && !names.insert(component.manifest.name.clone()) {
            return Err(TsxError::Manifest(format!(
                "duplicate component name `{}` in {}",
                component.manifest.name,
                component.source.display()
            )));
        }

        super::resolution::validate_module_graph(
            &component.source_text,
            &component.source,
            site_root,
        )?;
        let js = lower_tsx(&component.source_text, &component.source)?;
        let template = lower_template(&component.source_text, &component.source)?;
        lowered.push((component, js, template));
    }

    let content_root = site_root.join("content");
    let mut aliases = insular_core::template::Aliases::new()
        .with_components_root(dir.to_path_buf())
        .with_content_root(content_root.clone());

    for (component, _, template) in &lowered {
        aliases = aliases.with_precompiled(component.source.clone(), template.clone());
    }
    let (aliases, _) =
        crate::site::mdx::precompile_components(dir, aliases, &site_root.join(".insular"));
    let (aliases, _) = crate::site::mdx::precompile_components(
        &content_root,
        aliases,
        &site_root.join(".insular"),
    );

    let mut compiled = Vec::with_capacity(lowered.len());

    for (component, js, template) in lowered {
        let usage = crate::runtime::salt_assets::collect_usage(&template);
        let motion = collect_motion_usage(&template, &component.source, &aliases)?;
        let json_imports =
            super::lower::json_import_types(&component.source_text, &component.source)?;
        let relative = component
            .source
            .strip_prefix(dir)
            .unwrap_or(&component.source);
        let relative_source = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        compiled.push(CompiledComponent {
            source: component.source,
            relative_source,
            js,
            template,
            usage,
            motion,
            json_imports,
            manifest: component.manifest,
        });
    }
    Ok(compiled)
}

fn collect_motion_usage(
    template: &str,
    source: &Path,
    aliases: &insular_core::template::Aliases,
) -> Result<crate::runtime::motion_assets::MotionUsage, TsxError> {
    let analyzed = insular_core::template::analyze::analyze_with_aliases(template, source, aliases)
        .map_err(|error| TsxError::Template(format_template_error(&error)))?;

    Ok(crate::runtime::motion_assets::collect_usage_from_template(
        &analyzed,
    ))
}

fn format_template_error(error: &insular_core::TemplateError) -> String {
    error
        .diagnostics
        .iter()
        .map(|diagnostic| {
            format!(
                "{}:{}:{}: {}",
                diagnostic.path.display(),
                diagnostic.line,
                diagnostic.column,
                diagnostic.message
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Render the deterministic `components.json` manifest for compiled components.
pub fn components_json(components: &[CompiledComponent]) -> String {
    let mut output = String::from("{\"schemaVersion\":1,\"components\":[");
    for (index, component) in components.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        output.push_str("{\"source\":");
        write_json_string(&mut output, &component.relative_source);
        output.push_str(",\"template\":");
        write_json_string(&mut output, &component.template);
        output.push_str(",\"usage\":{\"salt\":[");
        for (index, action) in component.usage.actions.iter().enumerate() {
            if index > 0 {
                output.push(',');
            }
            write_json_string(&mut output, action);
        }
        output.push_str("],\"modifiers\":[");
        for (index, modifier) in component.usage.modifiers.iter().enumerate() {
            if index > 0 {
                output.push(',');
            }
            write_json_string(&mut output, modifier);
        }
        output.push_str("],\"scopes\":[");
        for (index, scope) in component.usage.scopes.iter().enumerate() {
            if index > 0 {
                output.push(',');
            }
            write_json_string(&mut output, scope);
        }
        output.push_str(&format!(
            "],\"bridge\":{}}}",
            component.usage.bridge_links || component.usage.bridge_stream
        ));
        output.push_str(",\"motion\":[");
        for (index, feature) in component.motion.feature_names().iter().enumerate() {
            if index > 0 {
                output.push(',');
            }
            write_json_string(&mut output, feature);
        }
        output.push(']');
        output.push_str(",\"jsonImports\":[");
        for (index, (specifier, type_text)) in component.json_imports.iter().enumerate() {
            if index > 0 {
                output.push(',');
            }
            output.push_str("{\"specifier\":");
            write_json_string(&mut output, specifier);
            output.push_str(",\"type\":");
            write_json_string(&mut output, type_text);
            output.push('}');
        }
        output.push_str("],\"manifest\":");
        output.push_str(&manifest_json(&component.manifest));
        output.push('}');
    }
    output.push_str("]}\n");
    output
}

/// Compile `dir` and write `<name>.js` plus `components.json` into `out_dir`.
pub fn compile_to_dir(dir: &Path, out_dir: &Path) -> Result<Vec<CompiledComponent>, TsxError> {
    let components = compile_components(dir)?;
    std::fs::create_dir_all(out_dir)
        .map_err(|error| TsxError::Io(format!("{}: {error}", out_dir.display())))?;
    for component in &components {
        let js_path = out_dir.join(format!("{}.js", component.manifest.name));
        std::fs::write(&js_path, &component.js)
            .map_err(|error| TsxError::Io(format!("{}: {error}", js_path.display())))?;
        let template_path = out_dir.join(format!("{}.html", component.manifest.name));
        std::fs::write(&template_path, &component.template)
            .map_err(|error| TsxError::Io(format!("{}: {error}", template_path.display())))?;
    }
    let manifest_path = out_dir.join("components.json");
    std::fs::write(&manifest_path, components_json(&components))
        .map_err(|error| TsxError::Io(format!("{}: {error}", manifest_path.display())))?;
    Ok(components)
}

fn write_json_string(output: &mut String, value: &str) {
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            other => output.push(other),
        }
    }
    output.push('"');
}

/// Drop a component's default export so the island wrapper can export the
/// runtime module contract as the module's single default export.
fn strip_default_export(js: &str) -> String {
    let mut output = String::with_capacity(js.len());
    let mut skipping = false;
    for line in js.lines() {
        let trimmed = line.trim_start();
        if skipping {
            if trimmed.ends_with(';') {
                skipping = false;
            }
            continue;
        }
        if trimmed.starts_with("export default ") {
            if !trimmed.ends_with(';') {
                skipping = true;
            }
            continue;
        }
        output.push_str(line);
        output.push('\n');
    }
    output
}

fn imports_name(js: &str, name: &str) -> bool {
    for line in js.lines() {
        let Some(rest) = line.trim_start().strip_prefix("import ") else {
            continue;
        };
        let clause = rest.split(" from ").next().unwrap_or(rest);
        let names = match clause.find('{') {
            Some(open) => {
                let after = &clause[open + 1..];
                let Some(close) = after.find('}') else {
                    continue;
                };
                &after[..close]
            }
            None => clause.split(',').next().unwrap_or(clause),
        };
        for part in names.split(',') {
            let identifier = part
                .trim()
                .trim_start_matches("type ")
                .split_whitespace()
                .next()
                .unwrap_or("");
            if identifier == name {
                return true;
            }
        }
    }
    false
}

/// Wrap lowered component JavaScript in an insular island module that exports
/// the runtime `init`/`update`/`view`/`listen` contract.
pub fn island_module(js: &str, export: &str) -> String {
    island_module_with_features(js, export, &[], &[])
}

/// Wrap lowered component JavaScript, wiring only the lifecycle hooks and
/// delegated events the component declares.
pub fn island_module_with_features(
    js: &str,
    export: &str,
    lifecycle: &[String],
    events: &[TsxEventSpec],
) -> String {
    let js = strip_default_export(js);
    let mut imports = Vec::new();
    for name in ["h", "defineComponent", "state"] {
        if !imports_name(&js, name) {
            imports.push(name);
        }
    }
    let prelude = if imports.is_empty() {
        String::new()
    } else {
        format!(
            "import {{ {} }} from \"./runtime.js\";\n",
            imports.join(", ")
        )
    };
    let has_lifecycle = !lifecycle.is_empty();
    let mut component_imports = vec![
        "seedIslandState as __seedIslandState",
        "transitionOutcome as __transitionOutcome",
        "transitionEvent as __transitionEvent",
    ];
    if has_lifecycle {
        component_imports.push("lifecycleHook as __lifecycleHook");
    }
    if !events.is_empty() {
        component_imports.push("componentEventListeners as __componentEventListeners");
    }
    let component_imports = component_imports.join(", ");
    let lifecycle_block = if has_lifecycle {
        lifecycle_hook_fields(lifecycle)
    } else {
        String::new()
    };
    let listen_extra = if events.is_empty() {
        ""
    } else {
        ".concat(__componentEventListeners(__component))"
    };
    format!(
        r#"{prelude}import {{ parseSaltBinding as __parseSalt }} from "./events.js";
import {{ {component_imports} }} from "./component.js";
{js}
const __component = {export};
export default {{
  init: (props, _root) => [
    __seedIslandState(__component, props),
    {{ tag: "none" }},
  ],
  update: (msg, model) => {{
    const transition = __component.transitions[msg.action];
    if (!transition) return [model, {{ tag: "none" }}];
    const result = transition({{
      state: model.state,
      props: model.props,
      event: msg.event,
      arg: msg.arg,
    }});
    const outcome = __transitionOutcome(result);
    return [
      outcome.kind === "state" ? {{ ...model, state: outcome.state }} : model,
      __transitionEvent(outcome),
    ];
  }},
  view: (model) => __component.render({{ props: model.props, state: model.state }}),
{lifecycle_block}  listen: () =>
    ["click", "input", "change", "keydown", "submit"].map((eventName) => ({{
      tag: "on",
      event: eventName,
      selector: `[data-insular-salt-${{eventName}}], [data-insular-salt-${{eventName}}] *`,
      msg: (event) => {{
        const target =
          event.target && event.target.closest
            ? event.target.closest(`[data-insular-salt-${{eventName}}]`)
            : null;
        const binding = __parseSalt(
          target ? target.getAttribute(`data-insular-salt-${{eventName}}`) : null,
        );
        return {{
          action: binding ? binding.action : "",
          arg: binding ? binding.arg : undefined,
          event,
        }};
      }},
    }})){listen_extra},
}};
"#
    )
}

fn lifecycle_hook_fields(lifecycle: &[String]) -> String {
    let mut fields = String::new();
    let declared = |name: &str| lifecycle.iter().any(|hook| hook == name);
    if declared("mount") {
        fields.push_str(
            "  mounted: (model, root, send) => __lifecycleHook(__component, \"mount\", model.props, model.state, undefined, root, send),\n",
        );
    }
    if declared("updated") {
        fields.push_str(
            "  updated: (model, previous, root, send) => __lifecycleHook(__component, \"updated\", model.props, model.state, previous.state, root, send),\n",
        );
    }
    if declared("unmount") {
        fields.push_str(
            "  unmounted: (model, root, send) => {\n    __lifecycleHook(__component, \"unmount\", model.props, model.state, undefined, root, send);\n  },\n",
        );
    }
    fields
}
