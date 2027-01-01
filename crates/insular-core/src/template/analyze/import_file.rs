//! Registration of file and directory component imports.

use std::path::Path;
use std::rc::Rc;

use crate::error::TemplateError;
use crate::template::ast::ComponentDef;

use super::analyze_component_source;
use super::analyzer::Analyzer;
use super::component::compute_scope_class;

pub(super) fn register_directory_import(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    root: &Path,
    html_path: &Path,
    tag: &str,
) -> Result<(), TemplateError> {
    if analyzer.report_duplicate_import(el, tag) {
        return Ok(());
    }

    if analyzer.stack.contains(html_path) {
        analyzer
            .diagnostics
            .push(analyzer.diagnostic(&el.span, &format!("cyclic import `{tag}`")));
        return Ok(());
    }

    let source = match std::fs::read_to_string(html_path) {
        Ok(source) => source,
        Err(err) => {
            analyzer
                .diagnostics
                .push(analyzer.diagnostic(&el.span, &format!("cannot read import `{tag}`: {err}")));
            return Ok(());
        }
    };

    analyzer.stack.push(html_path);
    let template = analyze_component_source(
        &source,
        html_path,
        &mut *analyzer.stack,
        &analyzer.aliases,
        Some(tag),
    )?;
    analyzer.stack.pop();

    let origin = analyzer.import_origin(el);
    let tag = tag.to_string();
    let scope_class = compute_scope_class(analyzer, html_path);
    let default_state = analyzer.aliases.precompiled_state(html_path).cloned();
    let def = Rc::new(ComponentDef {
        path: html_path.to_path_buf(),
        tag: tag.clone(),
        template,
        versioned: false,
        root: root.to_path_buf(),
        default_version: None,
        default_state,
        scope_class,
        builtin: None,
    });

    analyzer.imports.insert(tag.clone(), def);
    analyzer.import_origins.insert(tag, origin);
    Ok(())
}

pub(super) fn register_file_import(
    analyzer: &mut Analyzer<'_, '_>,
    el: &mrk_parse_html::Element,
    resolved: &Path,
    as_name: Option<&str>,
    href: &str,
    is_alias: bool,
) -> Result<(), TemplateError> {
    let tag = as_name.map(|a| a.to_ascii_lowercase()).unwrap_or_else(|| {
        if is_alias {
            href.to_ascii_lowercase()
        } else {
            resolved
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase()
        }
    });

    if analyzer.report_duplicate_import(el, &tag) {
        return Ok(());
    }

    if analyzer.stack.contains(resolved) {
        analyzer
            .diagnostics
            .push(analyzer.diagnostic(&el.span, &format!("cyclic import `{tag}`")));
        return Ok(());
    }

    let source = if let Some(precompiled) = analyzer.aliases.precompiled(resolved) {
        precompiled.to_string()
    } else {
        match std::fs::read_to_string(resolved) {
            Ok(source) => source,
            Err(err) => {
                analyzer.diagnostics.push(analyzer.diagnostic(
                    &el.span,
                    &format!(
                        "cannot read import `{tag}` at `{}`: {err}",
                        resolved.display()
                    ),
                ));
                return Ok(());
            }
        }
    };

    analyzer.stack.push(resolved);
    let template = analyze_component_source(
        &source,
        resolved,
        &mut *analyzer.stack,
        &analyzer.aliases,
        Some(&tag),
    )?;
    analyzer.stack.pop();

    let origin = analyzer.import_origin(el);
    let root = resolved.parent().unwrap_or(Path::new("")).to_path_buf();
    let scope_class = compute_scope_class(analyzer, resolved);
    let default_state = analyzer.aliases.precompiled_state(resolved).cloned();
    let def = Rc::new(ComponentDef {
        path: resolved.to_path_buf(),
        tag: tag.clone(),
        template,
        versioned: false,
        root,
        default_version: None,
        default_state,
        scope_class,
        builtin: None,
    });

    analyzer.imports.insert(tag.clone(), def);
    analyzer.import_origins.insert(tag, origin);
    Ok(())
}
