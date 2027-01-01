+++
id = "insular-0192"
title = "Author pages and layouts in TSX"
state = "done"
owner = "opencode"
attempts = 1
created = "2027-01-01T01:03:03Z"
+++

Allow pages and layouts to be authored in .tsx in addition to .html/.md (and .mdx content pages).

Current state: pages/ and layouts/ discovery and site build expect .html templates; TSX lowering exists under site/tsx for components (defineComponent, Props/state/transitions/render, islands, typecheck, evaluator).

Scope:
- Define the TSX authoring surface for pages and layouts (e.g. definePage/defineLayout helpers or agreed descriptor shape), how full-document vs fragment output is expressed, page props/defaults/sidecars/dynamic [param] routes, layouts receiving default/named page slots, and whether components/islands/effects can be used inside them.
- Wire discovery in runtime/index and site pipeline/build/check/ViewEngine/gallery/insular test where applicable; keep .html precedence rules and collision diagnostics deterministic; avoid recursing into component TSX or emitting component artifacts for page/layout TSX.
- Reuse the Rust-only TSX lowering, deterministic evaluator, semantic typecheck/authoring types and error propagation; produce located file:line:col diagnostics for unsupported page/layout features; no Node/npm path.
- Add unit/build/LSP/test-runner coverage for TSX pages and layouts (props, layouts slots, dynamic routes/sidecars, islands if supported), docs updates in build-pipeline.md/components.md/markdown docs as relevant.

Acceptance: agreed API documented, tests cover page and layout TSX builds and diagnostics, docs updated, ./scripts/check.sh green.

## Done evidence

TSX pages/layouts via definePage/defineLayout with defaults, slots, dynamic routes, diagnostics, ViewEngine/LSP/test-runner integration, docs, and green gate

## Done evidence

### Authoring surface and semantics
- Pages: `pages/**/*.tsx` export `definePage<Props>({ render, defaults?, document? })` (named or default export; helper from `@insular/runtime`). `render` receives `{ props }` and lowers through the shared Rust-only TSX template pipeline (`site/tsx/document.rs`, `template.rs` descriptor target). Sidecars (`pages/<stem>.json`) and dynamic `[param].tsx` route sidecars follow the HTML rules; `page.path` keeps the `.tsx` source path while `runtime/paths.rs` maps `.tsx` pages to the same URLs/outputs as `.html` (`/about/`, `/about.html`, `index.tsx` → `index.html`, `404.tsx` → `404.html`).
- Defaults: `defaults` is a deterministic evaluator object (top-level constants/JSON imports supported) merged at the lowest prop precedence (`defaults < site < data/* < sidecar < injected page`) through `runtime::props::merge_with_defaults`; reserved names and non-object values report located diagnostics.
- Documents/fragments: pages are fragments by default; `document: true` prepends `<!doctype html>` and marks full-document output, rejecting configured/sidecar layouts; a fragment rendering an `<html>` root reports a located diagnostic at the descriptor asking for `document: true`. Layouts use `defineLayout<Props>({ render, document? })` and `<slot>` / `<slot name="...">` with fallback children; pages fill named layout slots with top-level `<template slot="name">` elements. Layouts may be full documents; `document: true` prepends the doctype.
- Components/islands/effects: imported TSX/HTML/SVG/markdown components, `island="name"` islands, salt/bridge attributes, and `<Motion>` flow through the shared analyzer/renderer; pages/layouts are stateless (`state`/`transitions`/`lifecycle`/`events`/unknown options, spreads, non-plain options, non-boolean `document`, bad `defaults`, wrong descriptor helper/kind, module-boundary/import/lowering errors all report located `file:line:col` diagnostics; template analysis errors relocate to the descriptor line).

### Pipeline and integration
- Index (`runtime/index/scan.rs`, `layouts_data.rs`): pages `.html`/`.tsx`, dynamic routes, layouts `.html`/`.tsx`; same-stem `.html` wins over `.tsx` with a stderr warning; sidecars attach to the chosen stem.
- Site (`site/build` + `site/pipeline/render/tsx_page.rs`): build/check render and analyze TSX pages, typecheck all unique TSX pages/dynamic templates/layouts once per check, load TSX layouts through `Site::load_layout_template` for HTML, markdown, and TSX pages, check assets, and never emit page/layout TSX as `out/tsx/` component artifacts. Route collisions (e.g. TSX page vs markdown content) remain deterministic output-collision diagnostics before writing output.
- ViewEngine: loads TSX components (including state seeding) and markdown component aliases under the `site` feature, renders TSX pages/layouts (defaults, sidecars, slots, full-document diagnostics, layout errors), and reports a clear diagnostic when TSX support is compiled out (`default-features = false` check passes).
- LSP/authoring types: `typecheck_source` dispatches by path to component/page/layout contracts with located diagnostics; `runtime.d.ts` declares `definePage`, `defineLayout`, `PageOptions`/`LayoutOptions`, `PageDescriptor`/`LayoutDescriptor`, `PageContext`/`LayoutContext`, `PageRender`/`LayoutRender`; generated `tsconfig.json` includes `pages/**/*.tsx` and `layouts/**/*.tsx`.
- Test runner: `insular test` on a site's components directory ignores sibling TSX pages/layouts and tests components normally.

### Tests and docs
- Added `site/tsx/document_tests.rs`, `site/build/tests/part_25.rs`, `view_engine/tests/tsx.rs`, LSP page/layout diagnostics test, index/merge/test-runner tests, and authoring-type assertions.
- Updated README, `docs/build-pipeline.md`, `docs/components.md`, `docs/markdown.md`, `docs/lsp.md`, `docs/checks.md`, `docs/README.md`, `plan/cli.md`, and `PLAN.md` §11 row 215.
- Full gate `./scripts/check.sh` exit 0 under the shared lock; coverage gate reported 100% lines (30919/30919) and 100% functions (2906/2906) with 0 missed lines/functions; all Rust/JS/e2e checks and the scaffolded-site smoke test passed.

GLM review: blocking File URL-style nested index regression fixed on main in dc5083b (is_root_index root-only match + regression tests for pages/blog/index.html and .tsx); card evidence row number corrected in bcc5ade; re-review PASS.
