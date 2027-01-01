+++
id = "insular-0199"
title = "Docs/README review and prepare 0.6.0-alpha.14 release"
state = "idle"
created = "2027-01-01T17:57:14Z"
+++

Review all user-facing docs/READMEs against the merged changes since 0.6.0-alpha.13, update anything stale or missing, and prepare the next alpha release (0.6.0-alpha.14).

Changes since 0.6.0-alpha.13 (see CHANGELOG/PLAN/cards):
- Bug fixes/quality hardening cards 0112-0128: dev overlay SSE build-error event and payload guard, expression lexer numeric overflow rejection, component config typed errors/diagnostics, preview JSON errors (PreviewError), snapshot write failure propagation in insular test, typed gallery asset errors, LSP aliases via validated config parser, email title escaping, dev overlay build-error escaping, salt action argument validation at the boundary, deterministic directory sort in convert, injected home directory in output validation, all-findings insular.json validation, shared component manifest parsing/serialization, all-field manifest errors, watcher setup failure reporting, email built-in tokens.
- insular-0106: insular-cli ureq 2 -> ureq 3 migration (webpki-roots duplicate removed; new base64 duplicate recorded in docs/checks.md).
- insular-0109: dependency upgrades (oxc 0.164, notify 9, yaml_serde; tower-lsp deferred; research/dependency-upgrades.md; any allowlist/PLAN updates).
- insular-0186: declarative SVG motion and path animations (SVG targets, SVG attribute allowlist, pathDraw/pathFollow presets, deferred pathMorph, runtime path feature, docs/components.md, islands.md, README, PLAN rows and budgets) if merged before this card.
- insular-0198 (if completed before release): motion style delivery modes with generated per-page stylesheet default and inline opt-in (config table, motion docs, PLAN row/CSS-05 exception, budgets).

Docs/README review scope:
- README.md, crates/*/README.md, crates/insular-cli/docs/*.md, CHANGELOG.md, PLAN.md: verify every change above is accurately documented (config keys, motion API and SVG/path props, CLI error behavior, dependency allowlist/duplicate notes, docs/checks.md, docs/dev.md, docs/components.md, docs/email.md, docs/lsp.md, docs/architecture/design-system where relevant), fix omissions/inaccuracies/stale statements, check links/anchors and docs index/topics entries (e.g. new channels like bridge already registered; any new docs), and remove stale/contradictory notes (e.g. docs that still claim errors are ignored or defaults silently fallback).
- Bump active version references from 0.6.0-alpha.13 to 0.6.0-alpha.14 (Cargo.toml/Cargo.lock, README, crate READMEs, docs install snippets, PLAN status) while preserving historical alpha.13 references in CHANGELOG/research/cards.
- Add the 0.6.0-alpha.14 section to CHANGELOG.md summarizing all user-visible changes since 0.6.0-alpha.13.
- Run full ./scripts/check.sh green on the worktree (serialized under /tmp/insular-gate.lock); merge cleanly; remove worktree after merge.
- Release sequencing: only after this card is merged and the merged-main gate is green (and any held review decisions are resolved): tag v0.6.0-alpha.14 (annotated "insular 0.6.0-alpha.14"), push main and tag to origin and gitlab, and cargo publish all six crates in dependency order (insular-core, insular-macros, insular, insular-email, insular-lsp, insular-cli). Record tag/push/publish results in Done evidence. Do not tag/push/publish before the docs review and gate are green.
