# Checks

`scripts/check.sh` is the single repository gate, and it is a pre-release
check: GitHub Actions runs it for release tags (`v*`) and manual dispatch via
`.github/workflows/ci.yml` (Rust 1.99.1, Node.js 24, Cargo tools, npm
dependencies, and Playwright browsers are installed first), and the local
`pre-push` hook runs it when a release tag is pushed. Ordinary commits run the
leak check and Rust unit tests in `pre-commit`; pushes also run the leak check
and pushed-history scan in `pre-push`. All external dependencies resolve from
crates.io; run the full gate by hand before handing off work.

## What the gate runs

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo clippy -p insular-cli --features server --all-targets -- -D warnings`
- `cargo clippy -p insular-cli --features email --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo test -p insular-cli --features server`
- `cargo test -p insular-cli --features email`
- `cargo doc --workspace --no-deps`
- `cargo machete`
- `cargo audit`
- `./scripts/coverage.sh` (100% lines and functions via `cargo llvm-cov`)
- `cargo build -p insular-cli` (default and `server` features)
- `insular check --css` (tokens, OKLCH colors, contrast, print rules)
- `npm run check` in `crates/insular/js/runtime`, `crates/insular/js/salt`, and `js/e2e`
- `insular check examples/site` and a scaffolded `new`/`check`/`build` smoke
  test

## Rust-only TSX checks

`insular check`, `insular build`, `insular test`, `ViewEngine`, and the LSP
analyze, evaluate, and type-check TSX components, pages, and layouts with Rust
crates only (`oxc` plus the in-crate semantic pass and deterministic evaluator).
TSX pages export `definePage` from `pages/` and layouts export `defineLayout`
from `layouts/`; descriptors, `defaults`, and unsupported options are checked
with located `file:line:column` diagnostics. They do not spawn Node.js, Deno,
`npm`, or `tsc`, and TSX imports are limited to `@insular/runtime` and relative
files inside the site; bare package specifiers, `node_modules`, URLs, and
absolute paths fail with a located diagnostic. `insular email render` loads
`.tsx` email templates through the same Rust-only pipeline under the static
email-safe subset (`defineEmail`, `@insular/email`, local `.tsx`/`.html`/`.json`
imports), rejecting controls, scripts, islands, salt/bridge and other web-only
features with `path:line:column` diagnostics. The JavaScript packages below
still use `npm` for developing the browser runtime itself, not for using
Insular components in a site.

## Git hooks

`scripts/install-hooks.sh` points Git at the tracked `.githooks/` directory
(`git config core.hooksPath .githooks`):

- `pre-commit` runs `snagsniffer check` on the working tree (excluding the
  `.git` pointer file in linked worktrees) and `cargo test --workspace --lib
  --bins` — the Rust unit tests — so commits stay fast.
- `pre-push` runs `snagsniffer history` on the commit ranges being pushed,
  then `snagsniffer check`, and runs the full `scripts/check.sh` when the push
  contains a release tag (`refs/tags/v*`); ordinary branch pushes skip the
  full gate.

The full gate is therefore a pre-release check: run `./scripts/check.sh` by
hand before handing off work, and CI runs it when a release tag is pushed (or
dispatched manually).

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
size budget where the package has one. The runtime's `check-size.sh` also runs
`scripts/usage-report.mjs`, which prints the per-module breakdown plus the
per-usage and motion-feature footprints and enforces the per-usage caps. The
report resolves each usage's module closure from its bootstrap, direct imports
and runtime module imports; the HTML island view imports come from a fixture
that a Rust test keeps in sync with the generated view, and an unknown module
in a closure fails the report.
`oxlint` and `oxfmt` are pinned to exact versions in `package.json` and
configured by `.oxlintrc.json` and `.oxfmtrc.json`.

## Dependency audit

`cargo audit` runs on every `scripts/check.sh` invocation; run it directly
after `cargo update` as well. The 2027-01-01 run reports no vulnerabilities.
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

`cargo tree --workspace --duplicates` reports six version splits as of
2027-01-01:

- `base64` 0.22.1 (`oxc_transformer` 0.96.0) and 0.23.1 (`ureq` 3.6.1 and
  `ureq-proto` 0.7.3 via `insular-cli`). Collapsing is blocked by the pinned
  `oxc_*` set; `ureq` 3 requires `base64` 0.23.
- `bitflags` 1.3.2 (`lsp-types` 0.94.1 via `insular-lsp` and `tower-lsp`) and
  2.13.2 (`notify` and the `oxc_*` 0.96.0 set). Collapsing is blocked by the
  pinned `lsp-types`/`tower-lsp` versions.
- `hashbrown` 0.14.5 (`dashmap` via `tower-lsp` 0.20), 0.16.1 (`oxc_allocator`
  0.96.0), and 0.17.1 (`indexmap` via `oxc_transformer` and `serde_yaml`, plus
  `hashlink` via `saphyr`/`design-md`). Collapsing is blocked by the pinned
  `oxc_*` set, `tower-lsp`, `design-md`, and `serde_yaml`.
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

`webpki-roots` is no longer duplicated: `insular-cli` uses `ureq` 3.6.1, which
depends only on `webpki-roots` 1.0.11.

## Feature flags

Workspace feature flags are limited to features the code uses. The `tokio`
workspace dependency uses the explicit set
`["rt-multi-thread", "macros", "sync", "time", "net", "fs", "io-std", "io-util"]`
instead of `full`. `image`, `ravif`, `pulldown-cmark`, `clap`, `serde`, and
`tokio-stream` features are exercised by the crates that depend on them.
`insular`'s default features are `macros` and `site`; `insular-lsp` depends on
`insular` with `default-features = false, features = ["site"]`.
