//! Registration of versioned (manifest-backed) component imports.

use std::path::Path;
use std::rc::Rc;

use crate::error::TemplateError;
use crate::template::ast::ComponentDef;

use super::analyze_with_stack;
use super::analyzer::Analyzer;
use super::component::compute_scope_class;
use super::manifest::read_manifest;

pub(super) fn register_versioned_import(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    root: &Path,
    as_name: Option<&str>,
    href: &str,
    is_alias: bool,
) -> Result<(), TemplateError> {
    let manifest_path = root.join("manifest.json");

    let (name, version) = match read_manifest(&manifest_path) {
        Ok(pair) => pair,
        Err(message) => {
            analyzer.diagnostics.push(
                analyzer.diagnostic(&el.span, &format!("invalid component manifest: {message}")),
            );
            return Ok(());
        }
    };

    let tag = as_name.map(|a| a.to_ascii_lowercase()).unwrap_or_else(|| {
        if is_alias {
            href.to_ascii_lowercase()
        } else {
            name.to_ascii_lowercase()
        }
    });

    if analyzer.report_duplicate_import(el, &tag) {
        return Ok(());
    }

    let root_html = root.join(format!("{name}.html"));
    let root_tsx = root.join(format!("{name}.tsx"));
    let versioned_html = root
        .join("dist")
        .join(format!("v{version}"))
        .join(format!("{name}.html"));
    let versioned_tsx = root
        .join("dist")
        .join(format!("v{version}"))
        .join(format!("{name}.tsx"));

    let template_path = if root_html.is_file() {
        root_html
    } else if root_tsx.is_file() {
        root_tsx
    } else if versioned_html.is_file() {
        versioned_html
    } else if versioned_tsx.is_file() {
        versioned_tsx
    } else {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &el.span,
            &format!(
                "versioned component `{name}` has no template (expected `{name}.html`, `{name}.tsx`, `dist/v{version}/{name}.html`, or `dist/v{version}/{name}.tsx`)"
            ),
        ));
        return Ok(());
    };

    if analyzer.stack.contains(&template_path) {
        analyzer
            .diagnostics
            .push(analyzer.diagnostic(&el.span, &format!("cyclic import `{tag}`")));
        return Ok(());
    }

    let source = if let Some(precompiled) = analyzer.aliases.precompiled(&template_path) {
        precompiled.to_string()
    } else {
        match std::fs::read_to_string(&template_path) {
            Ok(source) => source,
            Err(err) => {
                analyzer.diagnostics.push(
                    analyzer.diagnostic(&el.span, &format!("cannot read import `{tag}`: {err}")),
                );
                return Ok(());
            }
        }
    };

    analyzer.stack.push(&template_path);
    let template = analyze_with_stack(
        &source,
        &template_path,
        &mut *analyzer.stack,
        &analyzer.aliases,
    )?;
    analyzer.stack.pop();

    let origin = analyzer.import_origin(el);
    let scope_class = compute_scope_class(analyzer, &template_path);
    let default_state = analyzer.aliases.precompiled_state(&template_path).cloned();
    let def = Rc::new(ComponentDef {
        path: template_path,
        tag: tag.clone(),
        template,
        versioned: true,
        root: root.to_path_buf(),
        default_version: Some(version),
        default_state,
        scope_class,
        builtin: None,
    });

    analyzer.imports.insert(tag.clone(), def);
    analyzer.import_origins.insert(tag, origin);
    Ok(())
}
