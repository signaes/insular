+++
id = "insular-0197"
title = "Docs/README review and prepare 0.6.0-alpha.13 release"
state = "done"
owner = "pi"
attempts = 1
created = "2027-01-01T03:23:22Z"
+++

Prepare the next alpha release (0.6.0-alpha.13) after the post-alpha.12 batch and verify all user docs/READMEs are up to date.

Since 0.6.0-alpha.12: @insular/components/ scoped MDX imports; @insular/content/ scoped MDX imports + {{ content() }} HTML import helper; HTML component types.ts Props sidecars (template/TSX/fixture/editor/package support); TSX pages and layouts (definePage/defineLayout, defaults/document mode/slots/dynamic routes, ViewEngine/LSP/test runner); TSX email components and templates (defineEmail/@insular/email, email-safe validation, CLI email render/types, authoring types); docs additions (dedicated bridge guide, TSX tag naming correction, distribution layouts, README features/sections); mrk-css 0.3.0 dependency bump.

Docs/README review scope:
- README.md, crates/*/README.md, crates/insular-cli/docs/*.md, CHANGELOG.md, PLAN.md status: verify every new feature is accurately documented (MDX scoped component/content imports, content helper, TSX pages/layouts, TSX email + CLI/API, types.ts sidecars + distribution/versioned component workflow, bridge guide/link, mrk-css 0.3.0 where relevant, current dependency allowlist), and no stale/contradictory statements remain.
- Fix any omissions/inaccuracies found (including docs index entries, README feature bullets/sections, links/anchors, stale alpha version strings).
- Bump active version references from 0.6.0-alpha.12 to 0.6.0-alpha.13 (Cargo.toml/Cargo.lock, README, crate READMEs, docs email/lsp install snippets, PLAN status) while preserving historical alpha.12 references in CHANGELOG/research/cards.
- Add the 0.6.0-alpha.13 CHANGELOG section summarizing all user-visible changes since alpha.12.
- Run full ./scripts/check.sh green; merge cleanly.
- After GLM reviews over the merged batch pass and after merge: tag v0.6.0-alpha.13 (annotated "insular 0.6.0-alpha.13"), push main/tag to origin and gitlab, and cargo publish all six crates in dependency order; record results in Done evidence.

## Done evidence

Docs/README review, 0.6.0-alpha.13 version/CHANGELOG/PLAN prep, README TSX email bullet/docs paragraph, full gate green on worktree

Release completed: annotated tag v0.6.0-alpha.13 created on eb9d245 (merged main after full ./scripts/check.sh exit 0) and pushed to origin and gitlab remotes; six crates published at 0.6.0-alpha.13 on crates.io in dependency order (insular-core, insular-macros, insular, insular-email, insular-lsp, insular-cli) with cargo publish verification green.
