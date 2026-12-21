+++
id = "insular-0083"
title = "Adapt insular to mrk-parse-html rename and GLM review nits"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:42:37Z"
+++

Resolve GLM review finding H-1 and low nits before commit.

- Sibling ../mrk-html was renamed to package mrk-parse-html (uncommitted). Update insular root Cargo.toml workspace dependency key/path, member Cargo.toml deps (insular-core, insular), Cargo.lock, and all `mrk_html::` -> `mrk_parse_html::` source/test imports; adapt to any API changes in the renamed parser; update docs/PLAN/research references and publish order (mrk-parse-html).
- L-1: update stale [patch.crates-io] comment in Cargo.toml (only mrk-components remains patched).
- L-2: rename private `AttributeValue` enum in insular-core/src/template/render/attribute.rs (e.g. ResolvedAttributeValue) to avoid collision with re-exported mrk::AttributeValue.
- L-3: make attribute-key comparison style consistent (as_str vs newtype PartialEq) across the touched code.
- L-4: rename `svg_void_elements_keep_closing_tags` to `svg_void_elements_render_closing_tags`.
- Re-run full verification (fmt/clippy/test/doc/coverage/scripts/check.sh) after sibling rename.

## Done evidence

Adapted insular to sibling package rename mrk-html -> mrk-parse-html: updated Cargo.toml workspace/member deps, Cargo.lock, all mrk_html imports, Span::start()/Position API, AttributeValue enum/as_deref/span, ParseErrors.span(), and tests. Fixed GLM nits L-1..L-4 and updated PLAN/docs/research. Full scripts/check.sh exit 0 end-to-end.
