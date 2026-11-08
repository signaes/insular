//! Small helper predicates and name utilities used by both lowering and
//! runtime code generation.

use std::path::{Path, PathBuf};

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::expr::{Expr as InsularExpr, PathSegment};
use insular_core::template::ast::{AttrChunk, Directive, Element, Node};

/// Normalize a path by resolving `.` and `..` segments lexically.
///
/// This does not touch the filesystem, so symlinks are preserved.
pub(crate) fn normalize_path(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::Prefix(_) | std::path::Component::RootDir => {
                result.push(component.as_os_str());
            }
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if result.file_name().is_some() {
                    result.pop();
                }
            }
            std::path::Component::Normal(name) => result.push(name),
        }
    }
    result
}

/// Whether an element uses any directive that requires runtime evaluation.
pub(crate) fn has_runtime_directives(el: &Element) -> bool {
    el.directives.iter().any(|d| {
        matches!(
            d,
            Directive::If(_)
                | Directive::ElseIf(_)
                | Directive::Else
                | Directive::Each { .. }
                | Directive::Html(_)
                | Directive::Island(_)
                | Directive::Bridge(_)
                | Directive::BridgeStream(_)
        )
    })
}

/// Whether an element has dynamic attributes or salt bindings that must be
/// evaluated at runtime.
pub(crate) fn has_dynamic_content(el: &Element) -> bool {
    !el.salt.is_empty()
        || el
            .attributes
            .iter()
            .any(|a| a.value.iter().any(|c| matches!(c, AttrChunk::Expr(_))))
}

/// True when a node is the lead of an `:if`/`:else-if`/`:else` branch chain.
pub(crate) fn is_if_lead(node: &Node) -> bool {
    matches!(
        node,
        Node::Element(el) if el.directives.iter().any(|d| matches!(d, Directive::If(_)))
    )
}

/// True when a node is an `:else-if` or `:else` continuation.
pub(crate) fn is_branch_continuation(node: &Node) -> bool {
    matches!(
        node,
        Node::Element(el)
            if el.directives
                .iter()
                .any(|d| matches!(d, Directive::ElseIf(_) | Directive::Else))
    )
}

/// If `expr` is a simple path `key` or `key.nested.path`, return the first
/// segment and the remaining segments. Used to choose cheap `Expr::Prop`/`Eval`
/// forms before falling back to a runtime helper.
pub(crate) fn simple_path(expr: &InsularExpr) -> Option<(&str, Vec<&str>)> {
    match expr {
        InsularExpr::Path(segments) if !segments.is_empty() => {
            let mut rest = Vec::new();
            for seg in segments.iter().skip(1) {
                match seg {
                    PathSegment::Ident(s) => rest.push(s.as_str()),
                    PathSegment::Index(_) => return None,
                }
            }
            match &segments[0] {
                PathSegment::Ident(s) => Some((s.as_str(), rest)),
                PathSegment::Index(_) => None,
            }
        }
        _ => None,
    }
}

/// Compute the Rust module path components for a component file relative to
/// the component root. Dash in directory names becomes underscore.
pub(crate) fn module_components(path: &Path, root_dir: &Path) -> Vec<String> {
    let path = normalize_path(path);
    let root_dir = normalize_path(root_dir);
    let relative = path.strip_prefix(&root_dir).unwrap_or(&path);
    relative
        .parent()
        .map(|p| {
            p.components()
                .filter_map(|c| c.as_os_str().to_str().map(|s| s.replace('-', "_")))
                .collect()
        })
        .unwrap_or_default()
}

/// Convert a kebab-case tag name into a PascalCase Rust identifier.
pub(crate) fn pascal_case(s: &str) -> String {
    s.split('-')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

/// Produce a Rust identifier for a prop setter, escaping Rust keywords.
pub(crate) fn safe_ident(name: &str) -> Ident {
    let normalized = name.replace('-', "_");
    let rust_name = if is_valid_ident(&normalized) {
        normalized
    } else {
        format!("r#{normalized}")
    };
    Ident::new(&rust_name, Span::call_site())
}

fn is_valid_ident(s: &str) -> bool {
    !matches!(
        s,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "try"
    )
}

/// Generate a path expression pointing from the current component file to the
/// builder struct for `def`.
pub(crate) fn component_path(
    current_file: &Path,
    root_dir: &Path,
    def: &insular_core::template::ast::ComponentDef,
) -> TokenStream2 {
    let current_file = normalize_path(current_file);
    let def_path = normalize_path(&def.path);
    let current_components = module_components(&current_file, root_dir);
    let def_components = module_components(&def_path, root_dir);

    let mut prefix_len = 0;
    while prefix_len < current_components.len()
        && prefix_len < def_components.len()
        && current_components[prefix_len] == def_components[prefix_len]
    {
        prefix_len += 1;
    }

    let supers = (prefix_len..current_components.len()).map(|_| quote! { super });
    let downs = def_components.iter().skip(prefix_len).map(|c| {
        let ident = Ident::new(c, Span::call_site());
        quote! { #ident }
    });
    let tag_stem = def_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&def.tag);
    let struct_name = pascal_case(tag_stem);
    let struct_ident = Ident::new(&struct_name, Span::call_site());

    quote! {
        #(#supers ::)* #(#downs ::)* #struct_ident
    }
}
