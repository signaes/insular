+++
id = "insular-0115"
title = "Report malformed component preview JSON instead of empty props"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-02, GEN-06. crates/insular/src/runtime/components/preview.rs:62-72: load_props returns an empty BTreeMap on read failure, invalid JSON, or non-object JSON, so a broken <name>.preview.json silently renders the default variant with no props. Conforming: return Result<Props, PreviewError> and surface the file path plus parse error to the gallery (or collect diagnostics) rather than treating absent data as an empty object. Verify with tests covering missing file, invalid JSON, array JSON, and valid object; run cargo test -p insular and the gallery tests.

## Done evidence

- `preview::load_props` now returns `Result<Props, PreviewError>` with `Io`, `Json` (path + `JsonError`), and `NotAnObject` variants; `PreviewError` implements `Display`/`Error` with the file path in every message.
- `list_preview_variants` returns `Result<Vec<Variant>, Vec<PreviewError>>`, sorts candidates deterministically (default first, named alphabetically), and reports every malformed preview file in one pass; missing preview files still yield an empty variant list.
- Gallery `render_component_preview` collects preview errors into the Diagnostics section, and skips the empty-props default variant when preview loading failed; valid previews render unchanged.
- Tests cover valid object, missing file, unreadable file, invalid JSON, non-object roots (`[]`, string, number, bool, null), deterministic ordering, components without preview files, and gallery diagnostics output.
- Docs updated: `README.md`, `crates/insular-cli/docs/components.md`, `plan/cli.md`.
- Full `./scripts/check.sh` under `/tmp/insular-gate.lock` passed (fmt, clippy all features, workspace/server/email tests, docs, machete, audit, 100% line/function coverage, builds, CSS check, TS runtime/salt/e2e suites, example and scaffolded site checks).
