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
    let versioned_html = root
        .join("dist")
        .join(format!("v{version}"))
        .join(format!("{name}.html"));

    let html_path = if root_html.is_file() {
        root_html
    } else if versioned_html.is_file() {
        versioned_html
    } else {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &el.span,
            &format!(
                "versioned component `{name}` has no template (expected `{name}.html` or `dist/v{version}/{name}.html`)"
            ),
        ));
        return Ok(());
    };

    if analyzer.stack.contains(&html_path) {
        analyzer
            .diagnostics
            .push(analyzer.diagnostic(&el.span, &format!("cyclic import `{tag}`")));
        return Ok(());
    }

    let source = match std::fs::read_to_string(&html_path) {
        Ok(source) => source,
        Err(err) => {
            analyzer
                .diagnostics
                .push(analyzer.diagnostic(&el.span, &format!("cannot read import `{tag}`: {err}")));
            return Ok(());
        }
    };

    analyzer.stack.push(&html_path);
    let template =
        analyze_with_stack(&source, &html_path, &mut *analyzer.stack, &analyzer.aliases)?;
    analyzer.stack.pop();

    let origin = analyzer.import_origin(el);
    let scope_class = compute_scope_class(&html_path);
    let def = Rc::new(ComponentDef {
        path: html_path,
        tag: tag.clone(),
        template,
        versioned: true,
        root: root.to_path_buf(),
        default_version: Some(version),
        default_state: None,
        scope_class,
    });

    analyzer.imports.insert(tag.clone(), def);
    analyzer.import_origins.insert(tag, origin);
    Ok(())
}
