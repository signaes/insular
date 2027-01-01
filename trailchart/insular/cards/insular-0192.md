+++
id = "insular-0192"
title = "Author pages and layouts in TSX"
state = "idle"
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
