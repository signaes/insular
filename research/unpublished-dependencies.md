# Unpublished and local dependencies before publishing insular

**Date:** 2026-12-19
**Ticket:** insular-0070
**Mode:** read-only audit (no Cargo.toml, Cargo.lock, source, script, or release tags were changed).

## Update 2026-12-21

- **Release status: first public alpha published.** `insular-core`,
  `insular-macros`, `insular`, `insular-email`, `insular-lsp`, and
  `insular-cli` `0.6.0-alpha.1` are published to crates.io from tag
  `v0.6.0-alpha.1`; APIs and formats may still change before 1.0. The CLI,
  email, and LSP crates no longer carry `publish = false`, reserving their
  crates.io names.
- Published on crates.io: `mrk 0.11.1`, `mrk-css 0.2.1`, and `tokens-color 0.1.5`.
- The insular workspace now resolves `mrk 0.11.1`, `mrk-css 0.2.1`, and
  `tokens-color 0.1.5` from crates.io; the local `mrk`/`mrk-css` paths and
  patches were removed. `mrk-css 0.2.1` now depends on `mrk ^0.11`, so the lock
  deduplicates to a single `mrk 0.11.1` (the earlier `mrk 0.10.0` entry from
  `mrk-css 0.2.0` is gone).
- `design-md` 0.2.0 is published on crates.io and is now a direct dependency of
  insular for generic Google Labs DESIGN.md parsing/flattening.
- `mrk-parse-html` 0.1.0 is now published on crates.io and insular resolves it
  from the registry (local path removed). `mrk-components` 0.1.0 is now published
  on crates.io and resolves from the registry; the last `[patch.crates-io]`
  entry was removed. All external dependencies are now registry versions.
  `mrk-style` 0.1.0 is also published on crates.io, though insular has no direct
  dependency on it yet.
- `js/runtime` and `js/salt` moved under `crates/insular/js/`; `build.rs`,
  `include_str!`, fixture tests, `scripts/check.sh`, `.gitignore`, and docs were
  updated. `cargo package --list -p insular` now includes all 105 JS files.
  `cargo publish --dry-run -p insular` passes with local patches for the still
  unpublished `insular-core` and `insular-macros`; without those patches it
  fails only on the unpublished `insular-core` dependency.
- The remaining P0 blockers from the original audit are resolved: all external
  dependencies and the internal crates `insular-core`, `insular-macros`, and
  `insular` now resolve from crates.io for `0.6.0-alpha.1`.
- Updated publish order: `tokens-color 0.1.5` (published) → `mrk 0.11.1`
  (published) → `mrk-parse-html 0.1.0` (published) → `mrk-css 0.2.0` (published) →
  `mrk-components 0.1.0` (published) → `insular-core` → `insular-macros` →
  `insular`.

## Summary

`insular` cannot be published yet. It has two classes of blockers:

1. **Unpublished sibling crates and missing required versions** (`mrk-html`,
   `tokens-color`, `mrk-css` 0.1.5, `mrk-components` with the insular v0.3 API,
   and the local `mrk` working tree).
2. **The `insular` crate package itself is incomplete**: `build.rs` and
   `include_str!` read `js/runtime/` and `js/salt/` from outside the crate
   directory, so the `.crate` produced by Cargo does not contain them.
   (Fixed 2026-12-21: both directories moved under `crates/insular/js/`.)

All six internal crate names (`insular`, `insular-core`, `insular-macros`,
`insular-cli`, `insular-email`, `insular-lsp`) are currently **not present on
crates.io** (API returns 404, "does not exist"). The `signaes` crates.io account
owns the three already-published sibling crates (`mrk`, `mrk-components`,
`mrk-css`).

## Method and evidence

Commands run from `/Users/thiagooliveira/Trabalho/Lib/insular`:

- `cargo metadata --no-deps --format-version 1`
- `cargo package --list -p <crate> --allow-dirty` for all six crates
- `cargo publish --dry-run --allow-dirty --locked -p insular-core`
- Inspected `Cargo.toml`, `Cargo.lock`, all `crates/*/Cargo.toml`,
  `examples/*/Cargo.toml`, and sibling `../*/Cargo.toml`
- `git -C ../<sibling> status/log/tag/remote/describe`
- crates.io API (`/api/v1/crates/<name>`, `/versions`, `/owners`,
  `/dependencies`) with a descriptive `User-Agent`

Evidence from the dry-run for `insular-core`:

```text
error: failed to prepare local package for uploading
Caused by:
  no matching package named `mrk-html` found
  location searched: crates.io index
  required by package `insular-core v0.4.3`
```

Evidence from `cargo package --list -p insular --allow-dirty`:

- 210 files listed, **0** entries matching `js/`
- no `README*` or `LICENSE*` in any of the six packages

## Sibling / external path dependencies

Workspace `[workspace.dependencies]`:

```toml
mrk = { path = "../mrk", version = "0.10" }
mrk-html = { path = "../mrk-html", version = "0.1.0" }
mrk-components = { path = "../mrk-components", version = "0.0.1" }
mrk-css = { path = "../mrk-css", version = "0.1.5" }
```

Workspace `[patch.crates-io]`:

```toml
mrk = { path = "../mrk" }
mrk-components = { path = "../mrk-components" }
mrk-css = { path = "../mrk-css" }
```

Transitive path dependency (not in workspace `[workspace.dependencies]`):

```toml
# ../mrk-css/Cargo.toml
tokens-color = { path = "../tokens-color", version = "0.1" }
```

| Crate | Local version | crates.io max | Published status | Local tags / git state | Blocking notes |
|---|---|---|---|---|---|
| `tokens-color` | 0.1.0 | none (404) | Not published | tag `v0.1.0` at HEAD `d5c5ae7`; clean | Must be published before `mrk-css`. No `LICENSE` file in repo despite `license = "MIT"`; README still says "Status: scaffold. The API is not implemented yet"; repository `https://forgejo.quiescente.com/Quiescente/tokens-color` returned HTTP 404; author email `quiescente.com` differs from other crates. |
| `mrk` | 0.10.1 | 0.10.0 | 0.10.0 published; 0.10.1 not | tag `v0.10.1` at `f6b9bbb`; HEAD `c6d2bde` is 2 commits ahead; **27 modified tracked files + `.DS_Store` uncommitted** | Workspace version requirement `0.10` can resolve to published 0.10.0, but local build uses `../mrk` via path and patch. HEAD is ahead of tag `v0.10.1`; do not move the existing tag. Commit/dirty state must be resolved; publish 0.10.1 only from the tagged commit, or bump to 0.10.2 for newer changes. |
| `mrk-html` | 0.1.0 | none (404) | Never published | no tags; clean; single commit `f135a21` | Requires `mrk` (`path = "../mrk", version = "0.10"`); remove path dependency/use registry version, commit, tag `v0.1.0`, publish after `mrk`. Repository metadata says `github.com/signaes/mrk-html` (HTTP 404 observed); remote is `gitlab.com:mrk6025644/mrk-html.git`. |
| `mrk-components` | 0.0.1 | 0.0.1 | 0.0.1 published, but incompatible with local | tag `v0.0.1` at `0d9896a`; HEAD `2ecd636` on branch `insular-v0.3`, 3 commits ahead of tag; `origin/main` is still at `v0.0.1` | Published 0.0.1 depends on `mrk ^0.9.0`; local HEAD depends on `mrk 0.10` via path and adds `Expr`/`PropType` variants needed by insular. **0.0.1 cannot be republished**; bump version (e.g. 0.0.2 or 0.1.0), update workspace requirement, merge/push branch, tag new version, publish after `mrk`. |
| `mrk-css` | 0.1.5 | 0.1.3 | 0.1.3 published; 0.1.5 not | tags up to `v0.1.3`; HEAD `e21640a` is 11 commits after `v0.1.3`; local `main`/`gitlab/main` at HEAD, `origin/main` at `a2f56fe` | Workspace requirement is `0.1.5`, which cannot be satisfied from crates.io (only 0.1.3 exists). Local code adds APIs used by insular (`parse_stylesheet_fallible`, public `StyleSheet::from_items`) and adds the `tokens-color` path dependency. Publish `tokens-color` first, remove the `tokens-color` path dependency (keep `version = "0.1"`), create tag `v0.1.5`, publish after `mrk` and `tokens-color`. |

### crates.io metadata observed for published siblings

- `mrk` 0.10.0: MIT (version metadata), repository/homepage
  `https://github.com/signaes/mrk`, owner `signaes`.
- `mrk-components` 0.0.1: MIT, `rust_version = "1.85"`, depends on
  `mrk ^0.9.0`, repository `https://github.com/signaes/mrk-components`, owner
  `signaes`.
- `mrk-css` 0.1.3: MIT, depends on `mrk ^0.9.0`, repository
  `https://github.com/signaes/mrk-css`, owner `signaes`.

## Internal workspace crates

| Crate | Version | `publish` flag | Publish decision | Dependencies (workspace/local) |
|---|---|---|---|---|
| `insular-core` | 0.4.3 | unset (publishable) | **Publish** | `mrk`, `mrk-html` |
| `insular-macros` | 0.4.3 | unset (publishable) | **Publish** (needed by `insular` default feature `macros`) | `insular-core` (normal), `proc-macro2`, `quote`; dev-dep `insular` |
| `insular` | 0.4.3 | unset (publishable) | **Publish** | `insular-core`, optional `insular-macros`, `mrk`, `mrk-html`, `mrk-components`, `mrk-css`, plus crates.io deps |
| `insular-email` | 0.4.3 | `false` | Stay private (current config) | `insular`, `insular-core`, `mrk` |
| `insular-lsp` | 0.4.3 | `false` | Stay private (current config) | `insular-core`, `tower-lsp`, `lsp-types`, `tokio`, `serde_json` |
| `insular-cli` | 0.4.3 | `false` | Stay private (current config; decision 47) | `insular`, `insular-core`, `mrk-css`, optional `insular-email`, optional `insular-lsp` |
| `examples/app`, `examples/backend-axum` | 0.1.0 | `false` | Not published | path dep on `insular` |

Notes:

- `insular`'s default feature is `macros = ["dep:insular-macros"]`, so
  `insular-macros` must exist on crates.io before `insular` is published even
  though it is optional.
- `insular-macros` has a dev-dependency on `insular`, while `insular` depends
  on `insular-macros`: a **dev-dependency cycle**. Cargo/crates.io normally
  permits dev-dependencies on not-yet-published crates, but verify this with
  `cargo publish --dry-run -p insular-macros` once `insular-core` is published.
- `insular-cli`, `insular-email`, and `insular-lsp` are private today. If
  `insular-cli` is ever published, `insular-email` and `insular-lsp` must be
  published (or removed from the published feature graph) first; `insular-cli`
  also has `include_str!` references to `../../../../docs/*.md` outside its
  crate directory, so its package would be incomplete too.
- `PLAN.md` decision 47 and `plan/milestones.md` T4.4 currently mention only
  `mrk-html → insular-core → insular`; they predate `insular-macros`,
  `mrk-css`/`tokens-color`/`mrk-components` dependencies, and the email/LSP
  crates. They should be updated when publishing is resumed (outside this
  read-only audit).

## Publish order (required)

Dependency order, with sibling crates included:

1. `tokens-color` 0.1.0 (no dependencies; needed by `mrk-css`)
2. `mrk` (0.10.1 from the existing tag, or a new bumped version from HEAD)
3. `mrk-html` 0.1.0 (needs `mrk`)
4. `mrk-css` 0.1.5 (needs `mrk` and `tokens-color`)
5. `mrk-components` new version, e.g. 0.0.2/0.1.0 (needs `mrk`)
6. `insular-core` 0.4.3 (needs `mrk`, `mrk-html`)
7. `insular-macros` 0.4.3 (needs `insular-core`; dev-dep cycle with `insular`)
8. `insular` (needs `insular-core`, `insular-macros`, `mrk`, `mrk-html`, `mrk-css`, `mrk-components`)

`insular-email`, `insular-lsp`, and `insular-cli` stay private (`publish = false`)
unless a new decision changes that. If they are published later, order is:
`insular-core → insular-macros → insular → insular-email/insular-lsp →
insular-cli`.

## Blockers before publishing `insular`

### P0 — must fix before any `cargo publish`

1. **`insular` package is missing the embedded JS runtime and salt bundles.**
   Fixed 2026-12-21: `js/runtime` and `js/salt` moved under `crates/insular/js/`;
   `build.rs` and `include_str!` now use crate-local paths. `cargo package
   --list -p insular` includes all JS files and `cargo publish --dry-run`
   verifies with local patches for the unpublished internal crates.
2. **Unpublished `mrk-html` 0.1.0** blocks `insular-core` (and therefore
   `insular`). Confirmed by `cargo publish --dry-run -p insular-core`.
3. **Unpublished `tokens-color` 0.1.0 and `mrk-css` 0.1.5** block `insular`.
   Published `mrk-css` is only 0.1.3, while the workspace requires 0.1.5 and
   uses APIs added after 0.1.3.
4. **`mrk-components` version collision/incompatibility.** Published 0.0.1
   depends on `mrk ^0.9.0`; local 0.0.1 depends on `mrk 0.10` and adds insular
   v0.3 variants. Bump the version and update `[workspace.dependencies]`
   (`mrk-components = { version = "<new>" }`), otherwise crates.io resolution
   picks the old incompatible 0.0.1.
5. **`mrk` local working tree is dirty and ahead of its tag.** Resolve the 27
   modified files in `../mrk`; do not move existing tag `v0.10.1`; publish from
   a clean commit/tag (or bump to a new patch version for HEAD changes).
6. **`insular` release version vs existing tag.** Workspace version is 0.4.3,
   but tag `v0.4.3` already points to an earlier commit and the working tree has
   substantial uncommitted changes after it (including decision 145 behavior
   changes). Commit the tree and bump the workspace version (e.g. 0.4.4 or
   0.5.0) with a new tag; update all internal workspace dependency versions
   (`insular-core`, `insular-macros`, `insular`) together.

### P1 — metadata / release hygiene

- **`[patch.crates-io]` removal:** remove the `mrk`, `mrk-components`, and
  `mrk-css` patch entries once those crates are published. Path entries in
  `[workspace.dependencies]` can remain for local co-development only if their
  version requirements match published versions; verify a clean checkout
  without sibling directories (`cargo publish --dry-run` already strips paths).
- **`tokens-color` path dependency in `../mrk-css/Cargo.toml`:** remove
  `path = "../tokens-color"` (keep `version = "0.1"`) before publishing
  `mrk-css`; `tokens-color` must be published first.
- **Sibling path deps in `../mrk-html` and `../mrk-components`:** remove
  `path = "../mrk"` (keep `version = "0.10"`) before publishing; `mrk` must be
  published first.
- **Sibling repo git state:** `mrk-components` HEAD is on branch `insular-v0.3`
  and `origin/main` is at `v0.0.1`; `mrk-css` local `main` is ahead of
  `origin/main`; `mrk` is ahead of `origin/main` and dirty. Commit, push, and
  tag the exact trees to be published.
- **Metadata gaps per crate:** all six internal crates inherit `authors`,
  `license`, `repository`, `homepage`, and set `description`, but have:
  - no per-crate `readme` field or `README.md` (root README is not packaged);
  - no `license-file = "../../LICENSE-MIT"` / included license file in the
    package;
  - no `documentation`, `include`, or `exclude` fields;
  - `keywords`/`categories` only on `insular-core`, `insular-macros`, and
    `insular` (missing on the private crates, harmless while private).
  `cargo package --list` confirmed no `README*` or `LICENSE*` files in any
  package. crates.io accepts `license = "MIT"`, but adding README/license-file
  and explicit `include`/`exclude` is recommended before release.
- **`tokens-color` metadata:** declared `license = "MIT"` but no `LICENSE-MIT`
  file; README still says the API is not implemented; repository URL
  `https://forgejo.quiescente.com/Quiescente/tokens-color` returned 404;
  author email is `thiago@quiescente.com` (different from `signaes.com`).
- **`mrk-html` repository metadata:** Cargo.toml points at
  `https://github.com/signaes/mrk-html` (HTTP 404 observed), while the git
  remote is `gitlab.com:mrk6025644/mrk-html.git`. `insular`'s own
  `repository`/`homepage` point at `github.com/signaes/insular` (HTTP 200)
  while `origin` is `gitlab.com:insularui/insular.git`; confirm the intended
  public URL before publishing.
- **MSRV mismatch with PLAN:** `PLAN.md` decision 24 and conventions say MSRV
  1.88, but workspace and all crate `rust-version` values are `1.99.1`
  (`rust-toolchain.toml` also pins `1.99.1`). Sibling crates were bumped to
  1.99.1 in their latest commits. This must be reconciled or recorded as a
  decision in `PLAN.md` §11 before publishing, because crates.io metadata will
  advertise `rust_version = 1.99.1`.
- **`serde_yaml` 0.9** is deprecated and pulls `unsafe-libyaml` (documented
  advisory warning in `docs/checks.md`); not an unpublished blocker, but a
  release risk worth tracking.

## Publish checklist (when ready to execute)

- [ ] Resolve dirty working trees in `../mrk` (and confirm all sibling repos
      are clean and pushed).
- [ ] Fix `insular` package layout so `crates/insular` contains all JS assets
      used by `build.rs`/`include_str!`; verify `cargo package --list -p insular`
      includes them.
- [ ] Bump `mrk-components` to a new version, update workspace requirement,
      merge/push branch, and tag.
- [ ] Add/fix `tokens-color` LICENSE, README status, and repository URL.
- [ ] Add per-crate README/license-file metadata and include rules as desired.
- [ ] Reconcile MSRV (1.88 per PLAN vs 1.99.1 in manifests) and record decision.
- [ ] Commit insular workspace changes; bump workspace version if not
      publishing from the existing tag; create new release tag (never move
      existing tags).
- [ ] Publish in order: `tokens-color 0.1.0` → `mrk` → `mrk-html 0.1.0` →
      `mrk-css 0.1.5` → `mrk-components <new>` → `insular-core 0.4.3` →
      `insular-macros 0.4.3` → `insular <new>`.
- [ ] For each crate, run `cargo publish --dry-run --allow-dirty --locked -p
      <crate>` before the real publish; confirm `mrk-html` resolves and the
      `insular-macros` dev-dependency cycle is accepted.
- [ ] After sibling crates are on crates.io, remove `[patch.crates-io]` and
      switch path dependencies to registry versions; run `cargo fmt --all
      --check`, clippy, tests, docs, `cargo machete`, `cargo audit`, and
      `insular check examples/site` from a clean checkout.
- [ ] Publish `insular-core`, `insular-macros`, then `insular`; verify docs.rs
      builds and `cargo add insular` from a fresh project.

## Unverified / limitations

- No crate was published, and no crates.io token was inspected; ownership was
  verified only through the public `/owners` endpoint for the three published
  siblings.
- crates.io 404 responses confirm the six internal names and `mrk-html` /
  `tokens-color` are not currently present, but do not guarantee name
  reservation or account permissions for future publication.
- Whether `cargo publish` accepts the `insular-macros` → `insular`
  dev-dependency cycle cannot be fully tested until `insular-core` (and its
  prerequisites) exist on crates.io.
- Sibling repository URLs `github.com/signaes/mrk-html` and
  `forgejo.quiescente.com/Quiescente/tokens-color` returned 404; they may be
  private, renamed, or incorrect, and were not otherwise verified.
