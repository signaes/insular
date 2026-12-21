+++
id = "insular-0081"
title = "Review mrk 0.11.1 / mrk-css 0.2.0 / tokens-color 0.1.5 migration with GLM"
state = "done"
owner = "glm-review"
attempts = 2
created = "2026-12-21T00:28:25Z"
+++

Run an independent read-only OpenCode review subsession using a GLM model (deepinfra/zai-org/GLM-5.3) of the migration work before committing.

Review scope:
- Insular uncommitted diff since commit 95788c8 (Cargo.toml/Cargo.lock, source API migration, tests, PLAN.md, docs/checks.md, research/unpublished-dependencies.md, trailchart cards 0072-0082).
- Prerequisite sibling working-tree changes in ../mrk-html and ../mrk-components (mrk 0.11.1 Cargo.toml/API migration) since insular depends on them by path.
- Check dependency resolution (mrk 0.11.1 registry, mrk-css 0.2.0 registry, tokens-color 0.1.5 registry, duplicate mrk 0.10.0 via mrk-css), API migration correctness (TagName/AttributeName/AttributeValue/KeyValue, Renderable, generated code), behavior/output changes (SVG closing tags), tests/coverage, docs accuracy, and any review findings.
- Read-only: do not modify files or commit; report prioritized findings with file:line and suggested fixes, or state clean areas. Fix any blocking findings before commit.

## Done evidence

READ-ONLY REVIEW COMPLETE. Diff correct & green: cargo check --all-targets OK; 1137 tests 0 failures (re-ran every built test binary after sibling rename broke cargo resolution); fmt OK; insular check gallery/site OK. Lock verified: mrk 0.11.1 + mrk-css 0.2.0 + tokens-color 0.1.5 from registry, mrk 0.10.0 only via mrk-css, no path/patch leaks, 7 documented duplicates match. API migration complete (no leftover 2-arg KeyValue / Cow element names), SVG closing-tag change recorded in decision 148, tests not weakened. LOW nits: stale patch comment Cargo.toml:52, private AttributeValue name collision with re-export, as_str vs == style mix, test name 'keep_closing_tags', per-attribute Cow::Owned alloc in lower/attribute.rs. HIGH sequencing risk: ../mrk-html renamed to mrk-parse-html mid-review (uncommitted), so the workspace currently cannot resolve and the gate cannot re-run; commit 0076 only after reverting/deferring the sibling rename or pairing it with the insular-side rename, then re-run scripts/check.sh (GEN-08).
