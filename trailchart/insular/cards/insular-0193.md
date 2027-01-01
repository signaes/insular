+++
id = "insular-0193"
title = "Author insular-email components and emails in TSX"
state = "done"
owner = "opencode"
attempts = 1
created = "2027-01-01T01:03:03Z"
+++

Extend insular-email so components and email templates can be authored in TSX, in addition to the current HTML email templates.

Current state: insular-email renders .html templates/components with built-in email-* components, inline-style/table markup, boilerplate wrapper, sanitization (strips islands/salt/bridge/data-insular-*), Rust EmailTemplate API and insular email render CLI.

Scope:
- Decide and implement TSX support for email components/templates: reuse the existing TSX lowering/evaluator/typecheck with an email-safe subset (reject controls, arbitrary widgets/scripts, and unsupported web-only features with located diagnostics), allow importing built-in email-* components and local email components, and support email-specific props/slots/conditionals/lists.
- Wire EmailTemplate::load/render and insular email render (and any email api/CLI) to accept .tsx email documents/components, or a TSX entry helper; keep HTML behavior and email client-safe sanitization (no islands/salt/bridge/runtime attributes) unchanged.
- Reuse existing insular-email dependencies (insular site/tsx pipeline is already a dependency; avoid new crates); add authoring types/editor support if applicable; update docs (crates/insular-cli/docs/email.md, README/components docs) and add snapshot/unit/CLI tests.

Acceptance: TSX email components/templates render safely and deterministically with diagnostics, tests/docs updated, ./scripts/check.sh green.

## Done evidence

TSX email components/templates with email-safe subset, diagnostics, authoring types, docs and tests

## Done evidence

- **TSX email contract:** `insular-email::EmailTemplate::load` now dispatches `.tsx` templates to `insular::site::tsx::compile_email_tsx`, reusing the shared TSX parser/manifest/typecheck/lowering pipeline in an email-safe mode. Static modules use `defineEmail` from `@insular/email` (`name` + `render`); built-in `email-*` components work as direct tags or `EmailContainer`/`EmailButton`/... named imports; local `.tsx` (explicit or extensionless) and `.html` default imports and relative `.json` data are supported, with reachable local TSX components precompiled into aliases and cycles reported.
- **Supported authoring surface:** props (`export type Props`), escaped interpolation/`??`, ternaries and `&&` conditionals, `.map()` lists, fragments, `<slot>` / named `<slot name=...>` with `<template slot=...>` fills, and all built-in email components. Core slot-name collection in `crates/insular-core/src/template/analyze/slot.rs` now traverses component invocations so slots inside `<email-section>`-style wrappers are valid.
- **Email-safe validation and diagnostics:** rejects controls and web-only elements (`script`, `style`, `iframe`, `form`, `button`, `input`, `select`, `textarea`, `svg`, media, `meta`, `link`, ...), arbitrary/unknown tags, unimported component tags, spread attributes, islands, salt/bridge, `data-insular-*`, event handlers, `@insular/runtime`/bare/`node_modules`/URL/unsupported imports, re-exports, non-default component imports, and `state`/`transitions`/`lifecycle`/`events`/unknown `defineEmail` options, all collected in one pass as `path:line:column` diagnostics (`EmailError::Diagnostics`). Lowering errors (for example `style={{...}}` or arbitrary JS in JSX) are also reported; rendering keeps the existing sanitizer (`data-insular-*` + script/style stripping) and boilerplate wrapper unchanged.
- **CLI/API/types:** `insular email render` accepts `.html` or `.tsx`; new `insular email types [--out <file>]` and `insular_email::authoring_types()` emit ambient `@insular/email` declarations for `defineEmail`, built-ins, `.html` imports and JSX (verified with `tsc --noEmit` in a scratch project). HTML loads/renders are unchanged.
- **Docs:** updated `crates/insular-cli/docs/email.md` (TSX contract, examples, supported surface, rejected features, authoring types), `crates/insular-cli/docs/README.md`, `components.md`, `patterns.md`, `checks.md`, `README.md`, `crates/insular-email/README.md`, crate RustDoc, and appended `PLAN.md` §11 decision row 211.
- **Tests:** 15 new `site::tsx::email` unit tests (valid lowering, local/nested components, JSON, slots, conditionals/lists, descriptor/import/JSX/attribute rejections, cycles, unreadable child, child props, lowering edge cases); `insular-email` tests for TSX render/snapshot determinism, local components with default/named slots, multi-diagnostic located errors, analyzer error mapping, missing file; `insular-core` test for slots inside component invocations; 4 CLI tests for `render` success/errors and `types` write/error + clap parse coverage. `scripts/check.sh` now also runs `cargo clippy -p insular-cli --features email --all-targets -- -D warnings` and `cargo test -p insular-cli --features email`.
- **Gate:** `./scripts/check.sh` under the shared lock exited 0 (fmt, clippy workspace/server/email, tests workspace/server/email, docs, machete, audit, llvm-cov 100% lines/100% functions, CLI builds, CSS checks, JS runtime/salt/e2e, example site check, scaffolded site new/check/build). Real CLI smoke: `insular email render welcome.tsx --props '{"name":"Ada"}'` rendered `Hi Ada`; `insular email types --out email.d.ts` wrote declarations.
