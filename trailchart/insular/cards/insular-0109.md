+++
id = "insular-0109"
title = "Track post-alpha dependency upgrades (oxc_*, tower-lsp, notify)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T09:19:20Z"
+++

Revisit the remaining duplicate/outdated dependency families after alpha: pinned oxc_* 0.96.0 vs current, tower-lsp 0.20/lsp-types 0.94 vs newer releases, notify 7 vs 9, and serde_yaml deprecation. Evaluate upgrades with full test/coverage/e2e gate and document decisions.

## Done evidence

Upgrade oxc 0.164.0, notify 9.0.1, yaml_serde; defer tower-lsp/lsp-types with documented rationale; gate green

## Done evidence

Post-alpha dependency upgrades applied: oxc_* 0.96.0 → 0.164.0, notify 7.0 → 9.0.1, serde_yaml 0.9 (deprecated) → yaml_serde 0.10.7; tower-lsp 0.20 / lsp-types 0.94 deferred with documented rationale.

## Implementation evidence

- **oxc_* 0.96.0 → 0.164.0** (`Cargo.toml`, `Cargo.lock`): chose `0.164.0` because latest `0.165.1` requires `smallvec 2.0` (Rust 1.100), above workspace MSRV `1.99.1` (`0.164.0` requires Rust 1.98). Migrated parser/transformer diagnostics (`.errors` → `.diagnostics`), `MangleOptions.top_level: Option<bool>`, `JSStr` text access (`crates/insular/src/site/text.rs` with lone-surrogate display fallback and unit tests), `BindingPattern`, `ObjectPropertyKind`/`PropertyKey::is_computed`, split `ExportDeclaration`/`ExportNamedDeclaration`/`ExportFromDeclaration`, `ArrowFunctionBody`, and AST changes across MDX, TSX lowering/evaluation/typecheck/email, types sidecar, runtime import rewriting, and `build.rs`/`ts_compile.rs`. Regenerated checked-in `crates/insular/js/runtime/dist` and `js/salt/dist` assets (minified output differs but budgets pass).
- **notify 7.0 → 9.0.1**: workspace and lock updated; dev/gallery watcher API unchanged; removes `instant` advisory.
- **serde_yaml 0.9 → yaml_serde 0.10.7**: `crates/insular/Cargo.toml` feature/dependency renamed and `runtime/markdown/parse.rs` migrated; removes deprecated `serde_yaml` and `unsafe-libyaml` advisory; `cargo audit` now reports only the existing `paste` warning.
- **tower-lsp 0.20 / lsp-types 0.94 deferred**: original `tower-lsp` 0.20.0 remains latest on crates.io; `lsp-types` 0.97 is incompatible with its trait signatures; `tower-lsp-f` 0.26.1 is a third-party fork on `gen-lsp-types` 0.11 with a different API/crate name. Recorded in `PLAN.md` §11 row 220 and `research/dependency-upgrades.md`.
- **Behavior note**: oxc 0.164 reports TS17000 for empty JSX attribute expressions (`prop={}`, `prop={/* comment */}`), now parse errors; empty JSX child expressions remain valid. Tests updated and documented in `crates/insular-cli/docs/components.md` and `markdown.md`.
- **Tests**: added/updated coverage for new AST shapes, `site::text` lone-surrogate and template-cooked fallbacks, local/re-export declaration shapes, object method/getter keys, block-body expression statements in TSX/email renders and `.map()` callbacks, sidecar type-only/value re-exports, and empty-attribute-expression parse errors.
- **Docs/ledger**: `PLAN.md` §11 rows 219–220, `plan/architecture.md` allowlist (`yaml_serde`), `plan/design-system.md`, `crates/insular-cli/docs/checks.md` (audit, duplicates, pinned decisions, measured coverage), `components.md` (TSX note and observed runtime sizes), `markdown.md`, `research/dependency-upgrades.md`.
- **Gate**: serialized `./scripts/check.sh` exit 0 (fmt, clippy workspace + server/email, workspace tests, docs, machete, audit, coverage 100% lines 34368/34368 and 100% functions 3188/3188, CSS, JS runtime/salt/e2e checks, example site check, scaffold smoke); worktree clean after commit.
