# npm/JSR publishing strategy for `@insular/runtime` and `@insular/salt`

Date: 2026-12-18
Status: decision record (research only; nothing published)
Card: insular-0020

## Question

How should the TypeScript/JavaScript packages under `js/runtime` and
`js/salt` be published for external consumers, while keeping the Rust CLI's
embedded runtime reproducible and avoiding an unmaintainable second release
channel?

## Evidence snapshot (observed in this repository)

- `js/runtime/package.json` and `js/salt/package.json` are both `0.1.0`,
  `"type": "module"`, and currently export TypeScript source
  (`"exports": { ".": "./src/mod.ts" }`). Neither has `files`, `license`,
  `repository`, `README.md`, or runtime dependencies.
- `js/e2e/package.json` is also named `@insular/e2e`, is `0.1.0`, and has no
  `"private": true`; it is an internal test fixture package and must not be
  published by accident.
- The Rust workspace version is `0.4.3` (`Cargo.toml`), tags `v0.4.2` and
  `v0.4.3` exist, and `crates.io` currently returns 404 for `insular`.
- `crates/insular/build.rs` regenerates `js/runtime/dist/*.js` and
  `js/salt/dist/**/*.js` from `js/*/src` using `oxc_transformer`; the dist
  files are checked in and embedded by `include_str!` in
  `crates/insular/src/site/island_assets.rs` and
  `crates/insular/src/site/salt_assets.rs`.
- Generated island views import `@insular/runtime`; the build injects an
  import map mapping that bare specifier to the embedded `runtime.js`. The CLI
  therefore has no runtime dependency on npm or Node.
- Salt is explicitly standalone: `js/salt/src` does not import the island
  runtime (PLAN decision 72), and the Rust build embeds per-page salt bundles.
- The repository origin is `git@gitlab.com:insularui/insular.git`, while
  `Cargo.toml` currently points `repository` at
  `https://github.com/signaes/insular`. At the start of research there was no
  CI workflow checked in; a concurrent uncommitted
  `.github/workflows/ci.yml` (GitHub Actions) appeared while this research was
  being written. The canonical repository/CI host must be settled before
  trusted publishing (see insular-0022).
- Public npm registry checks on 2026-12-18:
  - `GET https://registry.npmjs.org/@insular%2Fruntime` -> 404
  - `GET https://registry.npmjs.org/@insular%2Fsalt` -> 404
  - `GET https://registry.npmjs.org/-/org/insular/package` -> 200 `{}`
    (a nonexistent org returns 404), which suggests the `insular` scope/org
    may already exist; unauthenticated access cannot prove ownership.
  - `npm whoami` is not authenticated on this machine.
- JSR checks on 2026-12-18: `https://jsr.io/@insular/runtime/meta.json` and
  `https://jsr.io/@insular` both return 404.
- Current `npm pack --dry-run` for each package (without a `files` allowlist)
  would include `src/`, `tests/`, `tsconfig.json`, `vitest.config.js`,
  `scripts/check-size.sh`, and `dist/`: 28 files / ~84.8 KB unpacked for
  runtime, 66 files / ~94.9 KB unpacked for salt. This is evidence for a
  strict `files` allowlist in insular-0021.

## Registry options

| Option | Pros | Cons | Verdict |
|---|---|---|---|
| **Public npm** (`registry.npmjs.org`, scope `@insular`) | Universal default for npm/pnpm/yarn, bundlers, Node, Deno/Bun via `npm:`, CDNs; supports OIDC trusted publishing and automatic provenance from GitHub Actions or GitLab.com; no registry auth needed for consumers of public packages | Requires npm scope ownership; version immutable; package metadata must match the repository used for trusted publishing | **Recommended primary registry** |
| **JSR** (`jsr.io/@insular/*`) | Native TypeScript source, generated docs, Deno-first, npm compatibility layer automatically produces JS + `.d.ts`; OIDC publishing from GitHub Actions | Separate registry/config (`jsr.json`), separate release/version source, slow-type checks, GitHub-only OIDC (GitLab needs a token), scope unclaimed, and we already have a built-JS pipeline for the Rust CLI; dual publishing doubles support surface | Defer; revisit only on real Deno/JSR demand |
| **GitHub Packages** (`npm.pkg.github.com`) | Integrated with GitHub repo permissions/actions if the project lived on GitHub | Requires a GitHub repo/org whose owner matches the package scope (repo is currently on GitLab under `insularui`); npm installs require authentication even for public packages; no anonymous CDN/browser use; no npm trusted publishing/provenance | Reject for public packages |
| **Combination** (npm + JSR, or npm + GitHub Packages) | Can serve multiple ecosystems later | Two sources of truth for versions, CI jobs, and support; unnecessary for the current Rust/static-site consumers | Reject now; npm only |

### Recommendation

Publish to **public npm** as the canonical and only registry for the first
release. Keep the package names `@insular/runtime` and `@insular/salt`, with
`publishConfig.access = "public"`.

Before writing any publish code:

1. Authenticate interactively as a maintainer with 2FA and verify whether the
   existing `insular` scope is owned by this maintainer/org:
   `npm org ls insular` (or check org membership on npmjs.com). If the scope is
   not ours, do not publish under it; choose a fallback scope and record the
   change in `PLAN.md` §11. The natural fallbacks are `@insularui/*` (matches
   the GitLab group) or `@signaes/*` (current Cargo metadata).
2. Decide the canonical repository URL before publishing (see versioning and
   metadata below). npm trusted publishing validates `repository.url` against
   the CI repository; GitLab and GitHub currently disagree in this tree.
3. Mark `js/e2e` as `"private": true` in the implementation card so it can
   never be published.

JSR is not part of the initial release. If it is added later, publish it from
the same source/version as a separate, explicitly tested job; do not make JSR
the source of truth for the Rust-embedded `dist/` files.

## Package boundaries

Keep **two separate published packages**:

- `@insular/runtime`: the Elm-style island runtime (`vdom`, `expr`,
  `diffpatch`, `island`, `mountAll`). Consumed by generated island views,
  custom island modules, and bundlers.
- `@insular/salt`: the standalone salt interactivity layer (`core`, actions,
  modifiers, filters, bridge, scopes). Consumed by users who mount salt
  manually or build custom registries/bundles.

Rationale:

- Salt is intentionally decoupled from the island runtime (PLAN decision 72);
  a single package would force salt-only consumers to install runtime code and
  couple their version history.
- The two layers have separate size budgets and separate release cadence
  needs.
- Both packages have **zero runtime dependencies** and no `@insular/salt` ->
  `@insular/runtime` dependency. Shared helpers, if ever needed, should be a
  deliberate third package or duplicated deliberately; do not introduce a
  hidden dependency now.
- `@insular/e2e` is never published.
- The Rust CLI/`insular` crate remains the source of embedded browser assets
  for generated sites. It does not depend on npm at build or run time.

### Relation to Rust-generated artifacts

`js/*/src` is the source of truth. `js/*/dist` is a build artifact embedded by
the Rust crate and must stay in sync. Publishing npm packages from the same
source tree must not create a third copy of runtime code. The implementation
should make the JS build deterministic and verify in CI that regenerated
`dist/` matches the committed files (details in `research/npm-package-build.md`).

A known coupling risk to track separately: `crates/insular` embeds
`../../js/.../dist` via `include_str!`, so publishing the Rust crate to
crates.io will need those files to be inside the packaged crate or otherwise
addressed. This research does not change that; it only requires that npm
publishing use the same source and version-compatibility policy.

## Target consumers and what they install

| Consumer | Install | Import / usage |
|---|---|---|
| Browser ESM via import map or CDN | `@insular/runtime` (or URL to `dist/runtime.js`) | `import { mountAll } from "@insular/runtime"`; import map maps the bare specifier to the package's `dist/runtime.js` |
| Bundler app (Vite/Rolldown/webpack/esbuild) | `npm install @insular/runtime` | Normal bare import; `sideEffects: false` allows tree-shaking |
| Island module/view author in TypeScript | `npm install --save-dev @insular/runtime` | Import `VNode`, `IslandModule`, `none`, `on`, etc. from `@insular/runtime`; declarations must ship with the package |
| Salt consumer with custom registry/bundle | `npm install @insular/salt` | `import { mount, registry } from "@insular/salt"` or documented subpaths if added later |
| Playwright/e2e fixture inside this repo | No registry install; repo-local package or generated gallery assets | Keep internal fixtures off the public registry; if a fixture needs the package, use a local tarball/workspace dependency |
| Rust CLI / static-site user | Nothing from npm | `insular build` embeds `js/*/dist`; the generated import map resolves `@insular/runtime` locally |

The generated Rust site path must remain npm-free. The npm packages are for
external JavaScript/TypeScript consumers and for source-level island/salt
development, not a new runtime requirement for the CLI.

## Licensing, documentation, and support

- License is MIT (`LICENSE-MIT` at the workspace root). Each published package
  needs `"license": "MIT"` in `package.json` and a `LICENSE` file at the
  package root included in the tarball. Copy `LICENSE-MIT` to
  `js/runtime/LICENSE` and `js/salt/LICENSE` (or generate it in the build
  step) rather than relying on npm to reach outside the package directory.
- Each package needs its own `README.md` because the root README is primarily
  Rust/CLI documentation. Minimum content:
  - package purpose and whether it is standalone (`salt` vs `runtime`);
  - install/import example for browser and bundler;
  - supported browser/Node targets and the DOM types requirement;
  - compatibility table against `insular` crate versions;
  - link to `docs/islands.md` / `docs/salt.md` and the canonical repository;
  - license and issue tracker links.
- `package.json` metadata: `description`, `author`, `license`, `repository`
  (with `directory: "js/runtime"` or `"js/salt"`), `homepage`, `bugs`.
  Resolve the GitHub-vs-GitLab URL mismatch before first publish; trusted
  publishing depends on it.
- Changelog: per-package `CHANGELOG.md` (Keep a Changelog format), included in
  the tarball. See `research/npm-release-automation.md` for version/tag rules.
- Support policy: 0.x pre-1.0, best-effort support on the latest minor of each
  package; security/issue reports through the canonical repository; no LTS
  branch yet. Document that `0.x` minor releases may contain breaking changes.

## Versioning and Rust crate cadence

Observed: the Rust workspace is `0.4.3`, while both JS packages are `0.1.0`.
These are different products with different histories and different release
triggers.

Options:

1. **Align JS versions to the Rust crate (`0.4.3`)**: one mental model for
   compatibility, one tag family. But every Rust-only release would require
   republishing unchanged JS packages (or leaving versions out of sync), npm
   versions are immutable, and a Rust version bump would falsely signal a JS
   change. The Rust crate is not even published to crates.io yet.
2. **Lockstep single JS version** (runtime and salt always share one version,
   e.g. `0.1.0`): simpler tags/changelog, but forces a salt bump when only
   runtime changes and hides package boundaries.
3. **Independent semver per package** (`@insular/runtime` and `@insular/salt`
   each own their version): matches the two-package boundary, allows a release
   only when that package changes, and keeps Rust cadence independent. Cost:
   two tag patterns/changelogs and a documented compatibility matrix.

**Recommendation: independent semver per package**, decoupled from the Rust
workspace version, with an explicit compatibility table in both READMEs (and
`docs/`). Start at the current `0.1.0`. Examples:

- `runtime-v0.1.0`, `salt-v0.1.0` for the first releases (if both ship
  together, still two immutable tags);
- compatibility row such as “runtime 0.1.x / salt 0.1.x tested with insular
  0.4.x”; update the row whenever generated view imports or embedded dist
  contract changes;
- coordinate a release when a Rust change alters the generated `@insular/runtime`
  import surface, but do not bump npm versions for unrelated Rust-only commits.

## Acceptance criteria for follow-up implementation cards

A follow-up “npm package metadata and scope bootstrap” card is done when:

- [ ] Maintainer has verified `@insular` scope ownership (or a documented
      fallback scope is chosen and recorded in `PLAN.md` §11).
- [ ] Canonical repository URL is agreed and used consistently in package
      metadata (no GitHub/GitLab mismatch).
- [ ] `js/runtime` and `js/salt` both have `license`, `repository`, `homepage`,
      `bugs`, `description`, and `author` metadata plus package-local
      `README.md`, `LICENSE`, and `CHANGELOG.md`.
- [ ] `js/e2e` has `"private": true` and cannot be published accidentally.
- [ ] No `@insular/salt` -> `@insular/runtime` dependency exists, and both
      packages have zero runtime `dependencies`.
- [ ] Compatibility/versioning policy (independent semver + matrix) is written
      in docs/READMEs.
- [ ] No package has been published as part of this research card; first
      publish is gated by the build and release cards.

## Concrete next steps

1. Run the scope-ownership check with an authenticated maintainer account and
   record the result.
2. Resolve repository URL/metadata mismatch and decide whether GitLab CI or
   GitHub Actions is the release host (see insular-0022).
3. Implement package metadata/docs/license/private-e2e changes in a follow-up
   card.
4. Build outputs and tarball layout in `research/npm-package-build.md`.
5. Release automation/provenance in `research/npm-release-automation.md`.
