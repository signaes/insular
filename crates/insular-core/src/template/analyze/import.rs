//! Import element recognition and top-level import dispatch.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::Value;
use crate::error::TemplateError;
use crate::expr::{Expr, parse as parse_expr};
use crate::template::ast::{BuiltinComponent, ComponentDef, Template};
use crate::template::motion::{MOTION_IMPORT_HREF, MOTION_TAG};

use super::analyzer::Analyzer;
use super::import_file::{register_directory_import, register_file_import};
use super::import_versioned::register_versioned_import;
use super::names::{TagNameError, validate_tag_name};

/// Tracks the import chain to detect cycles.
#[derive(Debug, Default)]
pub(super) struct ImportStack {
    paths: Vec<PathBuf>,
}

impl ImportStack {
    pub(super) fn new() -> Self {
        Self { paths: Vec::new() }
    }

    pub(super) fn contains(&self, path: &Path) -> bool {
        self.paths.iter().any(|p| p == path)
    }

    pub(super) fn push(&mut self, path: &Path) {
        self.paths.push(path.to_path_buf());
    }

    pub(super) fn pop(&mut self) {
        self.paths.pop();
    }
}

pub(super) fn is_import_element(el: &mrk_parse_html::Element) -> bool {
    el.name == "link" && has_import_rel(el)
}

fn has_import_rel(el: &mrk_parse_html::Element) -> bool {
    el.attributes.iter().any(is_import_rel_attribute)
}

fn is_import_rel_attribute(attr: &mrk_parse_html::Attribute) -> bool {
    attr.name == "rel" && is_import_rel_value(attr.value.as_deref())
}

fn is_import_rel_value(value: Option<&str>) -> bool {
    value
        .map(|v| v.to_ascii_lowercase().starts_with("insular-import"))
        .unwrap_or(false)
}

pub(super) fn has_invalid_import_rel(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.starts_with("insular-import") && !lower.eq("insular-import")
}

pub(super) fn directory_tag(
    as_name: Option<&str>,
    is_alias: bool,
    href: &str,
    dir_name: &str,
) -> String {
    if let Some(name) = as_name {
        return name.to_ascii_lowercase();
    }

    if is_alias {
        return href.to_ascii_lowercase();
    }

    dir_name.to_string()
}

/// How an import `href` names its target.
enum ImportHref {
    /// A relative path or an alias name, resolved as before.
    Literal(String),
    /// The argument of `{{ components('...') }}`, resolved against the site's
    /// components root (or an alias name).
    Component(String),
    /// The argument of `{{ content('...') }}`, resolved against the site's
    /// content root (or an alias name).
    Content(String),
    /// A template expression that is not a single import helper call.
    Invalid(&'static str),
}

fn parse_import_href(href: &str) -> ImportHref {
    let trimmed = href.trim();

    let Some(inner) = trimmed
        .strip_prefix("{{")
        .and_then(|rest| rest.strip_suffix("}}"))
    else {
        return ImportHref::Literal(href.to_string());
    };

    match parse_expr(inner.trim()) {
        Ok(Expr::Call { name, args }) if name == "components" => match args.as_slice() {
            [Expr::Literal(Value::Str(path))] => ImportHref::Component(path.to_string()),
            _ => ImportHref::Invalid(
                "import `href` must be `components('path')` with one string literal",
            ),
        },
        Ok(Expr::Call { name, args }) if name == "content" => match args.as_slice() {
            [Expr::Literal(Value::Str(path))] => ImportHref::Content(path.to_string()),
            _ => ImportHref::Invalid(
                "import `href` must be `content('path')` with one string literal",
            ),
        },
        Ok(_) => ImportHref::Invalid(
            "import `href` expression must be `components('path')` or `content('path')`",
        ),
        Err(_) => ImportHref::Invalid("import `href` expression is not a valid expression"),
    }
}

/// Only relative paths that stay inside the components root are accepted.
fn is_safe_component_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.split('/').any(|segment| segment == "..")
}

/// Only relative document paths without empty, dot, or traversal segments are
/// accepted for content-helper imports.
fn is_safe_content_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains('\'')
        && !path.contains('"')
        && !path.contains('{')
        && !path.contains('}')
        && !path.chars().any(char::is_control)
        && !path
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
}

fn is_markdown_document(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("md" | "mdx")
    )
}

pub(super) fn register_import(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
) -> Result<(), TemplateError> {
    let Some(href_attr) = el.attributes.iter().find(|attr| attr.name == "href") else {
        analyzer.diagnostics.push(
            analyzer.diagnostic(&el.name_span, "import is missing required `href` attribute"),
        );
        return Ok(());
    };

    let Some(href) = href_attr.value.as_deref() else {
        analyzer
            .diagnostics
            .push(analyzer.diagnostic(&href_attr.name_span, "import `href` must have a value"));
        return Ok(());
    };

    let as_name = el
        .attributes
        .iter()
        .find(|attr| attr.name == "as")
        .and_then(|attr| attr.value.as_deref());

    let builtin_import = href.starts_with("insular:");

    if !builtin_import && report_invalid_import_name(analyzer, el, as_name) {
        return Ok(());
    }

    let (href, component_path, content_path) = match parse_import_href(href) {
        ImportHref::Literal(text) => (text, None, None),
        ImportHref::Component(path) => (path.clone(), Some(path), None),
        ImportHref::Content(path) => (path.clone(), None, Some(path)),
        ImportHref::Invalid(message) => {
            analyzer
                .diagnostics
                .push(analyzer.diagnostic(&el.span, message));
            return Ok(());
        }
    };

    if href.starts_with("insular:") {
        if href != MOTION_IMPORT_HREF {
            analyzer
                .diagnostics
                .push(analyzer.diagnostic(&el.span, &format!("unknown built-in import `{href}`")));
            return Ok(());
        }
        return register_builtin_motion_import(analyzer, el, as_name);
    }

    let is_alias = analyzer.aliases.contains_key(&href);
    let target = if let Some(path) = &component_path {
        let Some(resolved) = resolve_component_import(analyzer, el, href_attr, path) else {
            return Ok(());
        };
        resolved
    } else if let Some(path) = &content_path {
        let Some(resolved) = resolve_content_import(analyzer, el, href_attr, path) else {
            return Ok(());
        };
        resolved
    } else if let Some(aliased) = analyzer.aliases.get(&href) {
        aliased.clone()
    } else {
        analyzer
            .origin
            .parent()
            .unwrap_or(Path::new(""))
            .join(&href)
    };

    if is_versioned_component_dir(&target) {
        return register_versioned_import(analyzer, el, &target, as_name, &href, is_alias);
    }

    if target.is_dir() {
        let dir_name = target
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let tag = directory_tag(as_name, is_alias, &href, &dir_name);
        let html_path = target.join(format!("{dir_name}.html"));

        if html_path.is_file() {
            return register_directory_import(analyzer, el, &target, &html_path, &tag);
        }

        return register_file_import(analyzer, el, &target, as_name, &href, is_alias);
    }

    if has_unsupported_extension(&target) && analyzer.aliases.precompiled(&target).is_none() {
        let kind = if content_path.is_some() {
            "content"
        } else {
            "component"
        };
        analyzer
            .diagnostics
            .push(analyzer.diagnostic(&el.span, &format!("unknown {kind} `{href}`")));
        return Ok(());
    }

    register_file_import(analyzer, el, &target, as_name, &href, is_alias)
}

fn resolve_component_import(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    href_attr: &mrk_parse_html::Attribute,
    path: &str,
) -> Option<PathBuf> {
    if !is_safe_component_path(path) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &href_attr.name_span,
            &format!("invalid component path `{path}`: must be relative to the components root"),
        ));
        return None;
    }

    let resolved = match analyzer.aliases.resolve_component(path) {
        Some(resolved) => resolved,
        None => {
            analyzer.diagnostics.push(analyzer.diagnostic(
                &el.span,
                &format!("unknown component `{path}`: no components root is configured"),
            ));
            return None;
        }
    };

    if !resolved.exists() {
        analyzer
            .diagnostics
            .push(analyzer.diagnostic(&el.span, &format!("unknown component `{path}`")));
        return None;
    }

    Some(resolved)
}

fn resolve_content_import(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    href_attr: &mrk_parse_html::Attribute,
    path: &str,
) -> Option<PathBuf> {
    if !is_safe_content_path(path) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &href_attr.name_span,
            &format!("invalid content path `{path}`: must be relative to the content root"),
        ));
        return None;
    }

    let resolved = match analyzer.aliases.resolve_content(path) {
        Some(resolved) => resolved,
        None => {
            analyzer.diagnostics.push(analyzer.diagnostic(
                &el.span,
                &format!("unknown content `{path}`: no content root is configured"),
            ));
            return None;
        }
    };

    if !is_markdown_document(&resolved) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &el.span,
            &format!(
                "unsupported content import `{path}`: only .md and .mdx documents are supported"
            ),
        ));
        return None;
    }

    if !resolved.exists() {
        analyzer
            .diagnostics
            .push(analyzer.diagnostic(&el.span, &format!("unknown content `{path}`")));
        return None;
    }

    Some(resolved)
}

fn has_unsupported_extension(path: &Path) -> bool {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) => !ext.eq_ignore_ascii_case("html") && !ext.eq_ignore_ascii_case("svg"),
        None => false,
    }
}

fn is_versioned_component_dir(target: &Path) -> bool {
    target.is_dir() && target.join("manifest.json").is_file()
}

fn register_builtin_motion_import(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    as_name: Option<&str>,
) -> Result<(), TemplateError> {
    if report_invalid_import_name(analyzer, el, as_name) {
        return Ok(());
    }

    let tag = as_name
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| MOTION_TAG.to_string());

    if analyzer.report_duplicate_import(el, &tag) {
        return Ok(());
    }

    let origin = analyzer.import_origin(el);
    let path = PathBuf::from(MOTION_IMPORT_HREF);
    let def = Rc::new(ComponentDef {
        path: path.clone(),
        tag: tag.clone(),
        template: Template {
            origin: path,
            roots: Vec::new(),
            imports: BTreeMap::new(),
            props: Vec::new(),
        },
        versioned: false,
        root: PathBuf::new(),
        default_version: None,
        default_state: None,
        scope_class: None,
        builtin: Some(BuiltinComponent::Motion),
    });

    analyzer.imports.insert(tag.clone(), def);
    analyzer.import_origins.insert(tag, origin);
    Ok(())
}

fn report_invalid_import_name(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    as_name: Option<&str>,
) -> bool {
    let Some((as_name, message)) = invalid_import_name(as_name) else {
        return false;
    };

    analyzer.diagnostics.push(analyzer.diagnostic(
        &el.span,
        &format!("invalid import name `{as_name}`: {message}"),
    ));
    true
}

fn invalid_import_name(as_name: Option<&str>) -> Option<(&str, TagNameError)> {
    let as_name = as_name?;
    let message = validate_tag_name(as_name).err()?;
    Some((as_name, message))
}
