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

    let html_path = def
        .root
        .join("dist")
        .join(format!("v{version}"))
        .join(format!("{}.html", def.tag));

    if !html_path.is_file() {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &mrk_parse_html::Span::new(0, 0),
            &format!(
                "version `{version}` of component `<{}>` is not available at `{}`",
                def.tag,
                html_path.display()
            ),
        ));
        return Rc::clone(def);
    }

    if analyzer.stack.contains(&html_path) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            &mrk_parse_html::Span::new(0, 0),
            &format!(
                "cyclic import of version `{version}` of component `<{}>`",
                def.tag
            ),
        ));
        return Rc::clone(def);
    }

    let source = match std::fs::read_to_string(&html_path) {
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
    };

    let result = (|| -> Result<Template, TemplateError> {
        analyzer.stack.push(&html_path);
        let template =
            analyze_with_stack(&source, &html_path, &mut *analyzer.stack, &analyzer.aliases)?;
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

    let scope_class = compute_scope_class(&html_path);
    let versioned = Rc::new(ComponentDef {
        path: html_path.clone(),
        tag: def.tag.clone(),
        template,
        versioned: true,
        root: def.root.clone(),
        default_version: Some(version.to_string()),
        default_state: None,
        scope_class,
    });

    analyzer.versioned_defs.insert(key, Rc::clone(&versioned));
    versioned
}
