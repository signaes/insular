+++
id = "insular-0194"
title = "Implement types.ts Props sidecar for HTML components (finish insular-0155)"
state = "done"
owner = "opencode"
attempts = 1
created = "2027-01-01T01:11:40Z"
+++

Card insular-0155 (types.ts sidecar for HTML component props) is marked done with only spike 013 evidence; production support is not implemented yet (no code reads or packages types.ts (or <name>.types.ts) as a Props sidecar).

Implement the validated optional types.ts sidecar end-to-end:
- Convention: flat component <name>.types.ts beside <name>.html, directory component <name>/types.ts exporting a type-only Props (no value imports/exports); absent sidecar keeps props permissive.
- Extract prop metadata (required/optional names, primitive/string-literal union types) with oxc at site load/check; reject value imports/exports or invalid Props shapes with located diagnostics.
- Use sidecar metadata for TSX import typing (semantic check/child props and editor declarations), opt-in template prop checking, fixture/test-runner validation, and packaged component metadata/lock/normalization.
- Update component package/add/clone/update/downgrade file handling to include the sidecar in versioned layouts/manifests and git fetches; update docs/distribution/components/README with a real working example (remove the planned caveat in distribution.md).
- Add unit/integration/CLI tests for sibling and directory sidecars, error cases, packaging and TSX/template/fixture behavior; ./scripts/check.sh green.

## Done evidence

types.ts Props sidecar end-to-end: template/TSX/fixture checks, declarations, packaging, docs, tests

## Implementation evidence

- **Core schema + analyzer**: `insular_core::template::prop_schema` (`ComponentProps`, `ComponentProp`, `ComponentPropKind`, static-template/fixture checkers); `Aliases::with_prop_schema` / `prop_schema` keyed by canonical component path; `analyze_component_call` checks invocations when a schema is present (missing required, unknown, static literal mismatch; dynamic `{{ }}` and forwarded attributes allowed; kebab/snake normalization).
- **Sidecar extraction** (`crates/insular/src/site/types_sidecar/`): convention `sidecar_path` (flat `<name>.types.ts`; directory/versioned `types.ts` via matching parent name or `manifest.json`), oxc parser rejecting value imports/exports/runtime statements with `file:line:col`, extracting `export type Props` and simple `interface Props`, kinds string/number/boolean/string-literal unions with `Any` fallback for complex types, duplicate/member/key/shape diagnostics collected in one pass; `load_sidecars` wired into `Site::load` (diagnostics in `Site::check` and build failure), test runner aliases, CLI component-tree check, and LSP `load_aliases`.
- **TSX**: semantic child prop checks for `.html`/`.svg` imports from sidecar (missing/unknown/literal type mismatches, spread falls back to permissive); `write_authoring_types` emits `<name>.d.html.ts`/`d.svg.ts` beside valid sidecar components importing `Props`.
- **Fixtures/tests**: test runner validates fixture props against the component sidecar across all components/fixtures and reports every finding in one `TestRunnerError::PropValidation`; invalid sidecar diagnostics also reported there.
- **Distribution**: `component package` validates sidecar, copies/normalizes to `dist/v<version>/types.ts` (flat `<name>.types.ts` accepted), records its hash and rejects invalid sidecars before writing; `add`/`update`/`downgrade` install/verify it as a manifest file and local-modification checks cover it; `clone` fetches root `types.ts` or flat `<name>.types.ts` and writes `types.ts`, including git sources.
- **Tests**: unit tests for schema kinds/messages, sidecar parser valid/invalid shapes and diagnostics, path conventions, loader scanning/diagnostics, template analyzer checks, TSX semantic child props + spread/JSX-element fallbacks, declaration generation (incl. IO error), fixture validation (valid/invalid/directory/invalid sidecar/template violation), site check/build valid/invalid/versioned, CLI check tree, LSP diagnostics, package/add/clone/update/downgrade/git and CLI end-to-end (`types_sidecar_cli_check_build_test_and_package`). Docs updated: `crates/insular-cli/docs/components.md`, `crates/insular-cli/docs/distribution.md`, `README.md`, `PLAN.md` §11 row 211, `research/types-sidecar.md`.
- **Gate**: `./scripts/check.sh` (serialized under `/tmp/insular-gate.lock`) exit 0; coverage `TOTAL 48922 regions, 348 missed, 99.29%`, functions `2902/0 missed 100.00%`, lines `30753/0 missed 100.00%`; format/clippy/docs/machete/audit/JS/E2E/example/scaffold checks all green.
