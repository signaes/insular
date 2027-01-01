//! Render task collection from the site index.

use std::collections::BTreeSet;

use insular_core::Diagnostic;

use super::dynamic::{build_synthetic_sidecar, parse_dynamic_routes};
use super::dynamic_path::substitute_dynamic_path;
use super::{RenderSource, RenderTask, Site};

impl Site {
    pub(super) fn collect_render_tasks(&self) -> Result<Vec<RenderTask>, Diagnostic> {
        let mut tasks = Vec::new();

        for (page_path, entry) in &self.index.pages {
            tasks.push(RenderTask {
                logical_path: page_path.clone(),
                template_path: page_path.clone(),
                sidecar: entry.sidecar.clone(),
                source: source_for_path(entry.source_path.as_path()),
            });
        }

        for (page_path, entry) in &self.index.content {
            tasks.push(RenderTask {
                logical_path: page_path.clone(),
                template_path: page_path.clone(),
                sidecar: entry.sidecar.clone(),
                source: RenderSource::Markdown,
            });
        }

        for (page_path, entry) in &self.index.dynamic_pages {
            let routes = parse_dynamic_routes(page_path, &entry.sidecar)?;
            let mut seen: BTreeSet<String> = BTreeSet::new();

            for route in routes {
                let key = route.canonical_key();

                if !seen.insert(key.clone()) {
                    return Err(Diagnostic::new(
                        page_path,
                        1,
                        1,
                        format!("duplicate dynamic route params `{key}`"),
                    ));
                }
                let logical_path = substitute_dynamic_path(page_path, &route.params)?;
                tasks.push(RenderTask {
                    logical_path,
                    template_path: page_path.clone(),
                    sidecar: Some(build_synthetic_sidecar(&route)),
                    source: source_for_path(entry.source_path.as_path()),
                });
            }
        }

        Ok(tasks)
    }
}

fn source_for_path(path: &std::path::Path) -> RenderSource {
    if crate::runtime::paths::is_tsx_source(path) {
        RenderSource::Tsx
    } else {
        RenderSource::Html
    }
}
