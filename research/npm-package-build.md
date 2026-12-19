# npm package build outputs and declarations

Date: 2026-12-18
Status: design record (research only; no package.json/source changes made)
Card: insular-0021

## Question

What exactly should each published package contain, how should it be built,
and how do we verify the tarball works outside this repository?

## Evidence snapshot

- Current `js/runtime` and `js/salt` package exports point directly at
  `./src/mod.ts`; there are no `.d.ts` declarations, no `types` field, no
  `files` allowlist, no `sideEffects`, and no build script in `package.json`.
- `tsconfig.json` in both packages has `"noEmit": true`,
  `"allowImportingTsExtensions": true`, `"moduleResolution": "bundler"`, and
  includes `src`, `tests`, and `vitest.config.js`.
- Tests run with Vitest 5.1.0 and a custom Vite plugin that calls
  `oxc-transform` 0.157.0 to strip types from `.ts` files. Vite 8.3.6 and
  Rolldown 1.2.16 are present in the installed dependency tree.
- `crates/insular/build.rs` currently generates `js/*/dist` from `js/*/src`
  with Rust `oxc_transformer` + `oxc_codegen`, rewrites `.ts` import suffixes
  to `.js`, and deletes stale `.js` files. The generated files are checked in
  (`js/runtime/dist`: 5 modules; `js/salt/dist`: 28 modules including nested
  `actions/`, `filters/`, `modifiers/`, `scopes/`).
- `js/runtime/scripts/check-size.sh` budgets the **unminified** committed
  modules: 20 KiB raw / 8 KiB gzipped (runtime); 26 KiB raw / 12 KiB gzipped
  (salt). The scripts read `dist/*.js` files and do not include `.d.ts` or
  source maps.
- Source modules have no top-level DOM side effects: they only declare
  functions/types and a `registry` object; `document`/`window` use is inside
  functions. This makes `"sideEffects": false` safe and allows Node import
  smoke tests without a DOM.
- The working tree currently has uncommitted TS tooling changes from another
  task adding `oxlint` 1.98.0 and `oxfmt` 0.83.0 to package devDependencies and
  lockfiles, plus `.oxlintrc.json`/`.oxfmtrc.json` files and `npm run check`
  script updates. Do not overwrite those; the design below assumes they will
  land as part of the TS gate. Re-read the current package.json/scripts before
  implementing this design.
- A temporary local probe with Vite 8.3.6 (`build.lib` with all runtime
  entries + `build.rolldownOptions.output.preserveModules: true`,
  `preserveModulesRoot: "src"`) emitted the expected per-module ESM layout
  (`runtime.js`, `vdom.js`, `expr.js`, `diffpatch.js`, `island.js`) and
  source maps. No repository files were changed by that probe.

## Options weighed

### 1. Distribution format

| Option | Pros | Cons | Verdict |
|---|---|---|---|
| Ship `.ts` source only (current) | Zero build step for JSR; simple | Browsers cannot execute TypeScript; Node/`npm` consumers need a TS-aware loader; `.ts` import specifiers leak; no stable compiled API; `exports` breaks for normal bundlers; tests/scripts leak in tarball | Reject for npm |
| Compiled ESM `.js` + generated `.d.ts` | Works in browsers/bundlers/Node ESM; declarations give editor/TS types; source can stay TS; matches VoidZero toolchain | Requires a real build + declaration generation and keeping `dist` in sync | **Recommended** |
| Compiled JS only, no declarations | Smaller | Poor TS consumer experience; generated island code and library API lose types | Reject |
| Bundle to a single file | Fewer files; CDN-friendly | Changes module graph expected by Rust `include_str!`/import map and salt per-feature layout; makes per-module tree-shaking/debugging worse; changes size-budget semantics | Reject for primary output (optional later subpath/bundle if needed) |

**Recommendation:** publish compiled ESM JavaScript plus generated `.d.ts`
declarations, preserving the existing per-module file layout. Keep TypeScript
source in the repository, not in the npm tarball (except declarations).

### 2. Build toolchain

TS-10 requires the VoidZero toolchain: Vite/Rolldown for build, Vitest for
tests, Oxlint/Oxfmt for lint/format. Current repo already uses Vite + Vitest +
Oxc and is adding Oxlint/Oxfmt.

Options:

- **Vite 8 library mode with Rolldown `preserveModules`** (recommended):
  `vite build` with `build.lib.entry` for all source modules, `formats: ["es"]`,
  `minify: false`, `sourcemap: true`, and
  `build.rolldownOptions.output.preserveModules = true` /
  `preserveModulesRoot = "src"`. Emits per-file ESM matching the current module
  graph and keeps the toolchain compliant. Entry names must preserve the
  existing runtime `mod.ts` -> `runtime.js` mapping.
- **Direct Rolldown API/CLI** with the same `preserveModules` output: fewer
  Vite layers, but adds a direct `rolldown` devDependency and duplicates what
  Vite already configures; also fine if Vite's library wrapper gets in the way.
- **`oxc-transform` per-file Node script**: already a devDependency, minimal
  and closest to the current Rust `build.rs` output, but it leaves Vite/Rolldown
  out of the build job and duplicates type-stripping logic. Keep only as a
  fallback if `preserveModules` cannot reproduce the required layout.
- **Keep Rust `build.rs` as the package builder**: preserves current exact
  output, but makes npm publishing depend on a Rust toolchain and `cargo build`
  mutating tracked `js/*/dist` files; unacceptable for a portable npm build.

Declarations must come from `tsc` (the type checker is already TypeScript
5.9.3; Oxc strips types but does not emit declarations). Add a
`tsconfig.build.json` that extends the base config and sets:

```json
{
  "extends": "./tsconfig.json",
  "compilerOptions": {
    "noEmit": false,
    "declaration": true,
    "emitDeclarationOnly": true,
    "declarationMap": false,
    "rewriteRelativeImportExtensions": true,
    "rootDir": "src",
    "outDir": "dist",
    "target": "ES2022",
    "lib": ["DOM", "DOM.Iterable", "ES2022"],
    "types": []
  },
  "include": ["src"]
}
```

`rewriteRelativeImportExtensions` (TS 5.7+) rewrites `.ts` relative specifiers
to `.js` in emitted declarations so `.d.ts` files resolve under `NodeNext`
without post-processing. Verify the emitted `.d.ts` imports in the consumer
fixture; if any `.ts` specifier remains, fix the build config rather than
hand-editing declarations.

### 3. Relation to committed `js/*/dist` and Rust build.rs

`js/*/dist` is currently committed for two real reasons: `insular` embeds it
with `include_str!`, and the repository wants a build without Node/Deno at
cargo-build time. The npm package should publish that same `dist` output.

**Recommendation:**

- Make the JS build (Vite/Rolldown + `tsc`) the canonical generator of
  `js/*/dist` (`*.js` and `*.d.ts`), and keep the generated files committed so
  Rust's `include_str!` and a clean checkout remain self-contained.
- In a follow-up Rust card, change `crates/insular/build.rs` from
  “regenerate and overwrite dist on every cargo build” to “validate/use the
  committed dist” (or a deterministic check) so a Rust build cannot silently
  diverge from the npm build. At minimum, CI must run the JS build and
  `git diff --exit-code -- js/runtime/dist js/salt/dist` to prove committed
  output matches source.
- Keep `dist` layout compatible with `island_assets.rs` and
  `salt_assets.rs`: runtime has `runtime.js`, `vdom.js`, `expr.js`,
  `diffpatch.js`, `island.js`; salt keeps all nested module paths and `mod.js`.
- Do not include `src/`, `tests/`, `tsconfig*.json`, `vitest.config.js`, or
  `scripts/` in the published tarball. They remain repository-only.

### 4. Minification, size budgets, and source maps

- **Minification:** keep published JS unminified and readable, matching
  current `dist`. Consumers' Vite/Rolldown builds minify their own bundles;
  direct browser/import-map users get a small enough payload (~20 KiB raw /
  ~8 KiB gzip budget for runtime; ~26 KiB / ~12 KiB for salt). Minifying would
  obscure stack traces and make the existing raw/gzip budgets less comparable.
  If a CDN-minified variant is ever wanted, add it as a separate artifact, not
  by changing the primary build.
- **Check-size:** run `check-size.sh` against the freshly built `dist/*.js`
  (after build, before pack). It already excludes `.d.ts` and `.map`; preserve
  that. Any budget change is a decision-log entry, not a silent edit.
- **Source maps:** emit external `.js.map` files with `sourcesContent` so
  browser/consumer debugging maps back to `src/*.ts`. They are small for this
  codebase, are not executed by browsers, and do not affect the JS size gate.
  Ship them in `dist/` via the `files` allowlist. Declaration maps are
  optional; default off to keep the tarball lean.
- **Determinism:** no timestamps, no environment-dependent banners, sorted file
  output. Run the build twice in CI and compare `dist` (or `git diff
  --exit-code`) to enforce reproducibility.

### 5. Targets and package shape

- Target modern evergreen browsers + Node ESM: `"type": "module"`, ES2022
  output, DOM types in declarations. No CommonJS build. Document that TS
  consumers need the DOM lib (or `skipLibCheck`) because declarations mention
  `Document`, `Element`, `Event`.
- `"sideEffects": false` is safe because no module executes DOM work at import
  time; this enables tree-shaking of salt actions/features and runtime exports.
- Root export `.` only for the initial release, plus `./package.json` for tool
  compatibility. Do not expose a wildcard `./*` that leaks internal modules.
  Salt's per-feature modules remain available internally to the Rust embedder;
  if external consumers need `@insular/salt/actions/*` style imports, add
  explicit documented subpath exports later with types/import pairs.
- Add `"types"` at top level for older TS resolution, and conditional
  `exports` with `types` first, then `import`/`default`. Optionally set
  `unpkg`/`jsdelivr` to the main built file for CDN users, but document the
  import-map requirement for bare `@insular/runtime` imports.

## Recommended `package.json` shape

### `js/runtime/package.json`

```json
{
  "name": "@insular/runtime",
  "version": "0.1.0",
  "description": "Elm-style island hydration runtime for insular HTML components",
  "license": "MIT",
  "author": "Thiago Oliveira <thiago@signaes.com>",
  "repository": {
    "type": "git",
    "url": "git+https://gitlab.com/insularui/insular.git",
    "directory": "js/runtime"
  },
  "homepage": "https://gitlab.com/insularui/insular/tree/main/js/runtime",
  "bugs": { "url": "https://gitlab.com/insularui/insular/issues" },
  "type": "module",
  "sideEffects": false,
  "exports": {
    ".": {
      "types": "./dist/runtime.d.ts",
      "import": "./dist/runtime.js",
      "default": "./dist/runtime.js"
    },
    "./package.json": "./package.json"
  },
  "types": "./dist/runtime.d.ts",
  "files": ["dist", "README.md", "LICENSE", "CHANGELOG.md"],
  "publishConfig": { "access": "public" },
  "scripts": {
    "build": "vite build && tsc -p tsconfig.build.json",
    "test": "vitest --run",
    "test:watch": "vitest",
    "typecheck": "tsc --noEmit",
    "lint": "oxlint .",
    "format": "oxfmt --write .",
    "format:check": "oxfmt --check .",
    "check-size": "./scripts/check-size.sh",
    "prepack": "npm run build && npm run check-size"
  },
  "devDependencies": {
    "@types/node": "^26.6.6",
    "oxc-transform": "^0.157.0",
    "oxfmt": "0.83.0",
    "oxlint": "1.98.0",
    "typescript": "^5.9.3",
    "vitest": "^5.1.0"
  }
}
```

### `js/salt/package.json` (differences only)

- `"name": "@insular/salt"`, description for salt interactivity.
- `"repository.directory": "js/salt"`, homepage path `.../js/salt`.
- `"exports"."."` types `./dist/mod.d.ts`, import/default `./dist/mod.js`.
- `"types": "./dist/mod.d.ts"`.
- Same `files`, `sideEffects: false`, scripts, and zero runtime dependencies.

Notes:

- Repository URLs above are placeholders pending the canonical URL decision
  in `research/npm-publishing-strategy.md` / insular-0022; replace both with
  the chosen canonical URL (and make `homepage`/`bugs` match).
- Exact-pin policy: the shown `devDependencies` preserve current ranges in
  this research doc; the implementation card should pin build/publish tools
  (`vite`, `rolldown` if direct, `typescript`, `oxc-transform`, `vitest`,
  `oxlint`, `oxfmt`) to exact versions per TS-08 and commit lockfiles. Do not
  add a new bundler (no tsup/esbuild/webpack).
- `prepack` runs on both `npm pack` and `npm publish`; it makes the tarball
  self-building from a clean checkout. The release gate also runs `npm run
  build` explicitly and checks `git diff --exit-code -- dist`.

## Outputs

For runtime:

```
js/runtime/dist/
  runtime.js (+ runtime.js.map)
  runtime.d.ts
  vdom.js (+ .map), vdom.d.ts
  expr.js (+ .map), expr.d.ts
  diffpatch.js (+ .map), diffpatch.d.ts
  island.js (+ .map), island.d.ts
```

For salt: the same per-file JS/map/d.ts set for all 28 modules, preserving
`actions/`, `filters/`, `modifiers/`, `scopes/` subdirectories and `mod.js` /
`mod.d.ts`.

Published tarball contains only `package.json`, `dist/**`, `README.md`,
`LICENSE`, `CHANGELOG.md` (and npm's auto-included metadata files). Verify with
`npm pack --json` that `src/`, `tests/`, `scripts/`, and configs are absent.

## `npm pack` + clean-install smoke test plan

Add a repeatable script (e.g. `scripts/smoke-npm-packages.sh`) that runs in CI
and locally after build. It must use a temporary directory outside the repo
and never publish:

1. **Pack:** run `npm pack --json --pack-destination "$tmp"` in both packages;
   capture tarball paths. Assert the file list is allowlist-only and that
   every `exports`/`types` target exists in the tarball.
2. **Install clean fixture:** create `$tmp/consumer` with its own
   `package.json` (`"type": "module"`, no repo deps), run
   `npm install "$tmp"/insular-runtime-*.tgz "$tmp"/insular-salt-*.tgz
   --ignore-scripts --no-audit --no-fund` (offline/local tarballs; no network
   dependency if npm cache is populated; at minimum no registry package
   fetches because there are no runtime deps).
3. **Node import smoke:** from `$tmp/consumer`, run a Node ESM script that
   imports both packages and asserts key exports (`mountAll`, `h`, `none`,
   `createIsland` from runtime; `mount`, `registry`, `mountAll` from salt) and
   that importing does not require `document` at module-evaluation time.
4. **TypeScript consumer smoke:** run `tsc --noEmit` on a small fixture using
   `moduleResolution: "NodeNext"` (and another with `"bundler"`) importing
   types (`VNode`, `IslandModule`, `Action`, `Registry`) and checking no
   `.ts` source is referenced. This catches missing/broken `.d.ts` and
   relative import extension bugs.
5. **Bundler/browser smoke:** create a tiny Vite/Rolldown fixture importing
   `@insular/runtime` (and a named salt action), run `vite build` with
   `minify: false`, assert build succeeds and output contains no unresolved
   `@insular/runtime` import; optionally load a minimal page in Playwright and
   evaluate a hydration/interaction assertion.
6. **Negative checks:** assert `npm pack --dry-run --json` for `js/e2e` is
   blocked or private; assert tarballs contain no `src/`, `tests/`, `scripts/`,
   or `node_modules/`; assert `package.json` has no `dependencies`.
7. **Reproducibility:** run build twice and compare hashes/file contents of
   `dist` (and pack file lists) to ensure deterministic output.

## Acceptance criteria for follow-up implementation cards

- [ ] Build config exists for both packages using Vite/Rolldown per TS-10;
      `npm run build` from a clean checkout emits the documented `dist` layout
      (including runtime `mod.ts` -> `runtime.js`).
- [ ] `tsc -p tsconfig.build.json` emits `.d.ts` files with `.js` relative
      specifiers; `npm run typecheck`, `npm test`, `oxlint`, and
      `oxfmt --check` pass.
- [ ] `package.json` has `exports`, `types`, `files`, `sideEffects: false`,
      license/repository/README metadata, and no runtime `dependencies`.
- [ ] `npm pack --json` contents match the allowlist; `src/`, tests, scripts,
      and configs are excluded; LICENSE/README/CHANGELOG are included.
- [ ] `check-size.sh` runs on fresh build output and remains within the
      existing budgets.
- [ ] Smoke-test script passes: pack -> clean install -> Node import ->
      TS NodeNext/bundler typecheck -> Vite/Rolldown build -> optional browser
      load.
- [ ] Committed `dist` is regenerated by the JS build and CI verifies
      `git diff --exit-code`; Rust `build.rs` ownership/validation is resolved
      in its follow-up card.
- [ ] Nothing is published to npm as part of the build card.

## Concrete next steps

1. Add `tsconfig.build.json`, `vite.config.js` (or `vite.config.ts`), and build
   scripts; verify emitted runtime/salt layout against current `dist`.
2. Update `package.json` metadata/files/exports and copy LICENSE/README/
   CHANGELOG; pin tool versions.
3. Align `crates/insular/build.rs` (separate Rust card) so cargo build does not
   overwrite JS-owned build output; keep `include_str!` paths working.
4. Add the clean-install smoke script and wire it into the TS gate/CI.
5. Implement release automation/provenance per
   `research/npm-release-automation.md`.
