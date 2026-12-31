//! Client module resolution for TSX imports of child components.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_parser::Parser;
use oxc_span::SourceType;

use super::TsxError;
use super::discover_tsx_components;
use super::pipeline::is_versioned_tsx_source;

/// A generated client module for an HTML or SVG component imported by TSX.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClientModule {
    pub(crate) source: PathBuf,
    pub(crate) output: String,
    pub(crate) name: String,
}

/// Mapping from component source paths to emitted client module paths.
#[derive(Debug, Default)]
pub(crate) struct ClientImports {
    tsx: BTreeMap<PathBuf, String>,
    html: BTreeMap<PathBuf, ClientModule>,
}

impl ClientImports {
    /// Discover TSX components and their relative HTML/SVG child imports.
    pub(crate) fn discover(components_root: &Path) -> Self {
        let Ok(discovered) = discover_tsx_components(components_root) else {
            return Self::default();
        };
        let mut imports = Self::default();

        for component in &discovered {
            if is_versioned_tsx_source(components_root, &component.source) {
                continue;
            }
            let key = canonical_path(&component.source);
            imports
                .tsx
                .insert(key, format!("tsx/{}.js", component.manifest.name));
        }

        for component in &discovered {
            if is_versioned_tsx_source(components_root, &component.source) {
                continue;
            }
            for specifier in import_specifiers(&component.source_text) {
                let Some(resolved) = resolve_import_source(&component.source, &specifier) else {
                    continue;
                };
                let key = canonical_path(&resolved);
                if imports.tsx.contains_key(&key) {
                    continue;
                }
                let Some(module) = html_module(components_root, &resolved) else {
                    continue;
                };
                imports.html.entry(key).or_insert(module);
            }
        }

        imports
    }

    /// Resolve a relative import specifier to an emitted output path.
    fn resolve_output(&self, source: &Path, specifier: &str) -> Option<String> {
        let resolved = resolve_import_source(source, specifier)?;
        let key = canonical_path(&resolved);
        self.tsx
            .get(&key)
            .cloned()
            .or_else(|| self.html.get(&key).map(|module| module.output.clone()))
    }

    /// Generated HTML/SVG client modules, ordered by output path.
    pub(crate) fn html_modules(&self) -> Vec<ClientModule> {
        let mut modules: Vec<ClientModule> = self.html.values().cloned().collect();
        modules.sort_by(|left, right| left.output.cmp(&right.output));
        modules
    }
}

fn canonical_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn relative_output_path(components_root: &Path, source: &Path) -> String {
    let relative = source
        .strip_prefix(components_root)
        .unwrap_or(source)
        .components()
        .filter_map(|part| part.as_os_str().to_str())
        .collect::<Vec<_>>()
        .join("/");
    format!("tsx/{relative}.js")
}

fn html_module(components_root: &Path, source: &Path) -> Option<ClientModule> {
    let extension = source.extension().and_then(|ext| ext.to_str())?;
    if extension != "html" && extension != "svg" {
        return None;
    }
    let name = source
        .file_stem()
        .and_then(|stem| stem.to_str())?
        .to_lowercase();
    Some(ClientModule {
        source: source.to_path_buf(),
        output: relative_output_path(components_root, source),
        name,
    })
}

fn import_specifiers(source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    if !parsed.errors.is_empty() {
        return Vec::new();
    }
    let mut specifiers = Vec::new();
    for statement in &parsed.program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.import_kind.is_type() {
            continue;
        }
        specifiers.push(import.source.value.to_string());
    }
    specifiers
}

fn is_relative(specifier: &str) -> bool {
    specifier.starts_with("./") || specifier.starts_with("../")
}

fn resolve_import_source(source: &Path, specifier: &str) -> Option<PathBuf> {
    if !is_relative(specifier) {
        return None;
    }
    let parent = source.parent().unwrap_or(Path::new(""));
    let direct = parent.join(specifier);
    if direct.is_file() {
        return Some(direct);
    }
    if let Some(stripped) = specifier.strip_suffix(".js") {
        let without_js = parent.join(stripped);
        if without_js.is_file() {
            return Some(without_js);
        }
    }
    let base = specifier.strip_suffix(".js").unwrap_or(specifier);
    for extension in ["tsx", "ts", "js", "html", "svg"] {
        let candidate = parent.join(format!("{base}.{extension}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Compute a relative URL specifier from one output module to another.
pub(crate) fn relative_url(from_output: &str, to_output: &str) -> String {
    let from: Vec<&str> = from_output.split('/').collect();
    let to: Vec<&str> = to_output.split('/').collect();
    let from_dir_len = from.len().saturating_sub(1);
    let mut common = 0;
    while common < from_dir_len && common < to.len() && from[common] == to[common] {
        common += 1;
    }
    let mut parts: Vec<&str> = vec![".."; from_dir_len - common];
    parts.extend_from_slice(&to[common..]);
    let joined = parts.join("/");
    if joined.starts_with("..") {
        joined
    } else {
        format!("./{joined}")
    }
}

/// Rewrite relative component imports in lowered client JavaScript.
pub(crate) fn rewrite_client_imports(
    code: &str,
    source: &Path,
    importer_output: &str,
    imports: &ClientImports,
) -> String {
    let mut output = String::with_capacity(code.len() + 32);
    let mut rest = code;
    while let Some((index, prefix)) = next_import_marker(rest) {
        let (before, after_marker) = rest.split_at(index);
        output.push_str(before);
        output.push_str(prefix);
        let after = &after_marker[prefix.len()..];
        let Some(end) = after.find('"') else {
            output.push_str(after);
            rest = "";
            continue;
        };
        let specifier = &after[..end];
        match imports.resolve_output(source, specifier) {
            Some(target) => output.push_str(&relative_url(importer_output, &target)),
            None => output.push_str(specifier),
        }
        output.push('"');
        rest = &after[end + 1..];
    }
    output.push_str(rest);
    output
}

fn next_import_marker(text: &str) -> Option<(usize, &'static str)> {
    let from = text.find("from \"").map(|index| (index, "from \""));
    let side_effect = text.find("import \"").map(|index| (index, "import \""));
    match (from, side_effect) {
        (Some(left), Some(right)) => Some(if left.0 <= right.0 { left } else { right }),
        (Some(found), None) | (None, Some(found)) => Some(found),
        (None, None) => None,
    }
}

/// Compile an HTML/SVG component into a client component descriptor module.
pub(crate) fn compile_html_client_module(module: &ClientModule) -> Result<String, TsxError> {
    let template = insular_core::Template::parse_file(&module.source)
        .map_err(|error| TsxError::Template(format!("{}: {error}", module.source.display())))?;
    let view = crate::runtime::island_assets::generate_view(template.analyzed())
        .map_err(|error| TsxError::Template(format!("{}: {error}", module.source.display())))?;
    let runtime_import = relative_url(&module.output, "islands/runtime.js");
    let view = view
        .replacen(
            "from \"@insular/runtime\"",
            &format!("from \"{runtime_import}\""),
            1,
        )
        .replacen(
            "export default function view(model, send) {",
            "function view(model, send) {",
            1,
        );
    let name_literal =
        insular_core::json::encode(&insular_core::Value::Str(module.name.clone().into()));
    let mut output = view;
    output.push_str(&format!(
        "const __component = {{\n  name: {name_literal},\n  transitions: {{}},\n  render: ({{ props }}) => view(props ?? {{}}, () => {{}}),\n}};\n\nexport default __component;\n"
    ));
    Ok(output)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
