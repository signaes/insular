+++
id = "insular-0188"
title = "Docs and README review and prepare 0.6.0-alpha.12 release"
state = "done"
owner = "pi"
attempts = 1
created = "2026-12-31T22:32:30Z"
+++

Review all user-facing docs and READMEs against the latest merged changes, update anything stale or missing, prepare and release 0.6.0-alpha.12.

Docs/README review scope:
- README.md, all crates/*/README.md, crates/insular-cli/docs/*.md, CHANGELOG.md and PLAN.md status.
- Latest merged changes to cover: Rust-only TSX toolchain (module boundaries, evaluator, semantic typecheck, no Node/npm/tsc at site check/build/test), MDX interop (.mdx content pages and .md/.mdx components imported from HTML/TSX/markdown, test runner/LSP), declarative motion and its SSR/runtime behavior, declarative TSX bindings/state seeding/transition effects/lifecycle/events/channels, component VNodes/child imports/state ownership, wrapper-free range islands and island asset-graph planning, runtime minification/per-usage loading and budgets, PLAN slim charter + dependency allowlist in plan/architecture.md, restored docs.
- Expected stale fixes: README.md does not mention MDX content pages or .md/.mdx component imports, its TSX allowed-import list omits .md/.mdx, state-seeding paragraph should match instance-owned state vs stateless state prop; crate/docs links and LSP docs should mention TSX/MDX coverage where stale.

Release prep:
- Bump workspace/package/internal dependency versions to 0.6.0-alpha.12 in Cargo.toml/Cargo.lock and update active install/dependency snippets in README.md, crates/*/README.md, crates/insular-cli/docs/{lsp,email}.md and PLAN.md status; preserve historical alpha.11 references in CHANGELOG old sections/research/trailchart.
- Add the 0.6.0-alpha.12 section to CHANGELOG.md summarizing the user-visible changes since 0.6.0-alpha.11.
- Run full ./scripts/check.sh green; merge cleanly.
- After merge: tag v0.6.0-alpha.12 (annotated "insular 0.6.0-alpha.12"), push main and tag to origin and gitlab remotes, and cargo publish all six crates (insular-core, insular-macros, insular, insular-email, insular-lsp, insular-cli) in dependency order after preflight verification. Record tag/push/publish results in Done evidence.

## Done evidence

Docs/README review, snagsniffer hooks, 0.6.0-alpha.12 release prep

Release completed: annotated tag v0.6.0-alpha.12 created on 1edf37e and pushed to origin and gitlab remotes; six crates published at 0.6.0-alpha.12 on crates.io in dependency order (insular-core, insular-macros, insular, insular-email, insular-lsp, insular-cli) with cargo publish verification green.
