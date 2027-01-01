//! Resolution of `:version` directive requests against versioned components.

use std::rc::Rc;

use crate::error::TemplateError;
use crate::template::ast::{ComponentDef, Template};

use super::analyze_with_stack;
use super::analyzer::Analyzer;
use super::component::compute_scope_class;

pub(super) fn resolve_versioned_component(
    analyzer: &mut Analyzer<'_, '_>,
    def: &Rc<ComponentDef>,
    version: &str,
) -> Rc<ComponentDef> {
    if !def.versioned {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &mrk_parse_html::Span::new(0, 0),
            &format!(
                "`:version` is not allowed on non-versioned component `<{}>`",
                def.tag
            ),
        ));
        return Rc::clone(def);
    }

    let key = (def.root.clone(), version.to_string());

    if let Some(cached) = analyzer.versioned_defs.get(&key) {
        return Rc::clone(cached);
    }

    let version_dir = def.root.join("dist").join(format!("v{version}"));
    let html_path = version_dir.join(format!("{}.html", def.tag));
    let tsx_path = version_dir.join(format!("{}.tsx", def.tag));

    let template_path = if html_path.is_file() {
        html_path
    } else if tsx_path.is_file() {
        tsx_path
    } else {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &mrk_parse_html::Span::new(0, 0),
            &format!(
                "version `{version}` of component `<{}>` is not available at `{}`",
                def.tag,
                html_path.display()
            ),
        ));
        return Rc::clone(def);
    };

    if analyzer.stack.contains(&template_path) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &mrk_parse_html::Span::new(0, 0),
            &format!(
                "cyclic import of version `{version}` of component `<{}>`",
                def.tag
            ),
        ));
        return Rc::clone(def);
    }

    let source = if let Some(precompiled) = analyzer.aliases.precompiled(&template_path) {
        precompiled.to_string()
    } else {
        match std::fs::read_to_string(&template_path) {
            Ok(source) => source,
            Err(err) => {
                analyzer.diagnostics.push(analyzer.diagnostic(
                    &mrk_parse_html::Span::new(0, 0),
                    &format!(
                        "cannot read version `{version}` of component `<{}>`: {err}",
                        def.tag
                    ),
                ));
                return Rc::clone(def);
            }
        }
    };

    let result = (|| -> Result<Template, TemplateError> {
        analyzer.stack.push(&template_path);
        let template = analyze_with_stack(
            &source,
            &template_path,
            &mut *analyzer.stack,
            &analyzer.aliases,
        )?;
        analyzer.stack.pop();
        Ok(template)
    })();

    let template = match result {
        Ok(template) => template,
        Err(err) => {
            analyzer.diagnostics.extend(err.diagnostics);
            return Rc::clone(def);
        }
    };

    let scope_class = compute_scope_class(analyzer, &template_path);
    let default_state = analyzer.aliases.precompiled_state(&template_path).cloned();
    let versioned = Rc::new(ComponentDef {
        path: template_path,
        tag: def.tag.clone(),
        template,
        versioned: true,
        root: def.root.clone(),
        default_version: Some(version.to_string()),
        default_state,
        scope_class,
        builtin: None,
    });

    analyzer.versioned_defs.insert(key, Rc::clone(&versioned));
    versioned
}
