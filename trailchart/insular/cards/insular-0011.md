+++
id = "insular-0011"
title = "Refactor nested ifs per GEN-24"
state = "done"
owner = "rust-nested-if"
attempts = 1
created = "2026-12-18T17:00:38Z"
+++

GEN-24: never nest one `if` inside another — return early, fold the condition, match on it, or extract a named helper.

A scan of non-test code finds nested ifs across:
- insular-core: template/analyze.rs, template/render.rs, json.rs, expr/lexer.rs, expr/parser.rs, template/salt/parser.rs
- insular: site/build.rs, site/salt_assets.rs, site/components.rs, site/props.rs, site/assets.rs, site/markdown.rs, site/js_view_codegen.rs, site/css.rs, site/test_runner.rs, codegen.rs, site/design.rs, site/config.rs, site/index.rs
- insular-macros: lib.rs, codegen/runtime.rs, codegen/lower.rs, codegen/runtime/each.rs, codegen/lower/attribute.rs, codegen/lower/text.rs
- insular-cli: health.rs, convert_cmd.rs, add.rs, dir.rs, generate.rs, update.rs, package.rs, git.rs, gallery.rs, main.rs, docs_cmd.rs
- insular: build.rs

Fix crate by crate with tests unchanged; keep fmt, clippy and scripts/check.sh green.

Acceptance: no nested `if` remains in non-test code.
