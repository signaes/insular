# Checks

`scripts/check.sh` is the single local gate. No CI configuration is checked in:
the GitLab remote has no `.gitlab-ci.yml`, and the workspace cannot build from a
clean checkout because `mrk-parse-html` (package directory `../mrk-html`) and
`mrk-components` are unpublished sibling path crates referenced from
`[workspace.dependencies]`; `mrk`, `mrk-css`, and `tokens-color` now resolve
from crates.io. Run the gate locally before
handing off; RUST-09's CI half remains unmet until those crates are published
and a CI host is configured.

## What the gate runs

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo clippy -p insular-cli --features server --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo test -p insular-cli --features server`
- `cargo doc --workspace --no-deps`
- `cargo machete`
- `cargo audit`
- `./scripts/coverage.sh` (100% lines and functions via `cargo llvm-cov`)
- `cargo build -p insular-cli` (default and `server` features)
- `insular check --css` (tokens, OKLCH colors, contrast, print rules)
- `npm run check` in `js/runtime`, `js/salt`, and `js/e2e`
- `insular check examples/site` and a scaffolded `new`/`check`/`build` smoke
  test

## Coverage gate

`scripts/coverage.sh` runs the RUST-15 / GEN-19 gate:

```sh
cargo llvm-cov --workspace --all-targets \
  --fail-under-lines 100 \
  --fail-under-functions 100
```

The default report prints Regions, Functions, and Lines together; regions are
reported alongside as a secondary signal, while lines and functions are gated at
100%. `scripts/check.sh` runs this gate on every local check run.

Measured on 2026-12-18 (Rust 1.99.1, `cargo-llvm-cov` 0.9.4):

| Metric | Coverage |
| --- | --- |
| Lines | 100.00% (18064/18064) |
| Functions | 100.00% (1818/1818) |
| Regions | 99.15% (28708/28953) |

Current coverage by crate:

| Crate | Lines | Functions | Regions |
| --- | --- | --- | --- |
| `insular` | 100.00% | 100.00% | 99.19% |
| `insular-cli` | 100.00% | 100.00% | 99.08% |
| `insular-core` | 100.00% | 100.00% | 98.83% |
| `insular-email` | 100.00% | 100.00% | 99.39% |
| `insular-lsp` | 100.00% | 100.00% | 99.70% |
| `insular-macros` | 100.00% | 100.00% | 99.71% |

All crates meet the 100% line and function gate; regions remain a secondary
signal below 100% and are reported, not gated.

### Coverage exclusions

There are currently no unreachable-line exclusions: `scripts/coverage.sh`
passes no `--ignore-filename-regex`, and no source file is excluded. Stable Rust
1.99.1 rejects `#[coverage(off)]` as an experimental feature, so an unreachable
path cannot be marked in source; it must be removed or refactored instead. Any
future unreachable path must be removed the same way, or recorded here with a
written reason if a file-level exclusion is ever unavoidable.

## CSS static checks

`insular check --css [root]` validates `examples/**/*.css` (skipping `dist`,
`node_modules`, `out`, and `*-out` directories) and the embedded `GALLERY_CSS`
in `crates/insular-cli/src/gallery/styles.rs`. It reports `file:line:col`
diagnostics for:

- raw hex, RGB/HSL/OKLCH color functions, named color keywords, and raw
  length/time or component numeric literals outside token definitions (literal
  lengths are allowed inside `@page`);
- undefined `var(--token)` references and gallery component `@import` rules;
- light and dark contrast pairs, with explicit per-project waivers and errors
  for stale or unknown waivers;
- dark-theme token swaps, `@page`, `@media print`, and
  `prefers-reduced-motion: reduce` rules.

The default output is the human-readable pass/error report. The global `--json`
flag emits `{ "ok", "stylesheets", "passed", "diagnostics" }` with structured
diagnostics and exits non-zero when any check fails.

## Accessibility and HTML validation

`js/e2e/tests/a11y.spec.ts` runs `html-validate` and `axe-core` over the
rendered DOM in Chromium: the example site pages, every gallery component
preview page, the Rust-embedded `app` output, and the `backend-axum` pages. It
runs as part of `js/e2e`'s `npm run check`, so `scripts/check.sh` executes it on
every local check run.

Waivers are explicit and documented in the test file:

- `no-trailing-whitespace` is disabled because rendered output preserves source
  whitespace (invariant 6).
- `attribute-boolean-style` and `attribute-empty-style` are disabled because
  `page.content()` serializes boolean and empty attributes as `attr=""`.
- `prefer-native-element` is disabled because the shadcn checkbox implements an
  ARIA checkbox on a button so it can carry the styled indicator and salt
  binding.

The accessibility audit runs once in Chromium; layout and interaction checks run
in Chromium and WebKit.

Each JavaScript package's `check` script is the TypeScript gate: `tsc --noEmit`,
`oxlint`, `oxfmt --check`, `vitest run` (or Playwright for `e2e`), and the bundle
size budget where the package has one. `oxlint` and `oxfmt` are pinned to exact
versions in `package.json` and configured by `.oxlintrc.json` and
`.oxfmtrc.json`.

## Dependency audit

`cargo audit` runs on every `scripts/check.sh` invocation; run it directly
after `cargo update` as well. The 2026-12-19 run reports no vulnerabilities.
Three unmaintained transitive crates remain as non-failing warnings:

- `instant` 0.1.13 (`RUSTSEC-2024-0384`), via `notify` → `notify-types`. No fixed
  upgrade is available; revisit when `notify` replaces it.
- `paste` 1.0.15 (`RUSTSEC-2024-0436`), via `ravif` → `rav1e`. No fixed upgrade
  is available; it is a build-time proc macro for AVIF encoding.
- `unsafe-libyaml` 0.2.11 (`RUSTSEC-2024-0449`), via `serde_yaml` 0.9
  (deprecated). No fixed upgrade is available; revisit when the site config
  parser moves off `serde_yaml`.

These warnings are reported, not silenced. If an advisory ever needs to be
ignored, add the ignore with a written reason in this file and in
`.cargo/audit.toml`.

## Duplicate crate versions

`cargo tree --workspace --duplicates` reports seven version splits as of
2026-12-21:

- `bitflags` 1.3.2 (`lsp-types` 0.94.1 via `insular-lsp` and `tower-lsp`) and
  2.13.2 (`notify` and the `oxc_*` 0.96.0 set). Collapsing is blocked by the
  pinned `lsp-types`/`tower-lsp` versions.
- `hashbrown` 0.14.5 (`dashmap` via `tower-lsp` 0.20), 0.16.1 (`oxc_allocator`
  0.96.0), and 0.17.1 (`indexmap` via `oxc_transformer` and `serde_yaml`).
  Collapsing is blocked by the pinned `oxc_*` set and `tower-lsp`.
- `mrk` 0.10.0 (transitive dependency of `mrk-css` 0.2.0) and 0.11.1
  (workspace/insular dependency). Collapsing requires a new `mrk-css` release
  that depends on `mrk` 0.11.
- `miniz_oxide` 0.8.9 (`png` 0.18.1 via `image`) and 0.9.1 (`flate2` via
  `oxc-browserslist`, `png`, and `ureq`). Collapsing is blocked by the
  transitive `png`/`flate2` versions; revisit when they align.
- `syn` 2.0.119 (proc macros such as `oxc-miette-derive`, `phf_macros`,
  `tower-lsp-macros`, and `rav1e`'s proc macros) and 3.0.9 (proc macros such as
  `async-trait`, `clap_derive`, `serde_derive`, `thiserror-impl`, and
  `tokio-macros`). Collapsing requires upstream proc macros to move to `syn` 3.
- `tower` 0.4.13 (`tower-lsp` 0.20 via `insular-lsp`) and 0.5.3 (`axum` 0.8.9
  via `backend-axum` and `insular-cli`). Collapsing is blocked by
  `tower-lsp` 0.20.
- `webpki-roots` 0.26.11 (`ureq` 2.12.1 via `insular-cli`) and 1.0.11
  (`webpki-roots` 0.26.11 depends on it). Collapsing requires `ureq` to depend
  directly on `webpki-roots` 1.x.

## Feature flags

Workspace feature flags are limited to features the code uses. The `tokio`
workspace dependency uses the explicit set
`["rt-multi-thread", "macros", "sync", "time", "net", "fs", "io-std", "io-util"]`
instead of `full`. `image`, `ravif`, `pulldown-cmark`, `clap`, `serde`, and
`tokio-stream` features are exercised by the crates that depend on them.
