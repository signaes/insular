# Changelog

All notable changes to insular are recorded here. Releases are pre-release
alpha versions until 1.0.

## 0.6.0-alpha.15 (2027-01-01)

Dependency update: `mrk-css` 0.3.1.

- **CSS parser fix (`mrk-css` 0.3.1):** a declaration block whose final
  declaration omits the trailing semicolon (for example `.card { color: red }`)
  now parses in `insular check --css` validation and component style scoping,
  and malformed CSS still returns a `ParseError` diagnostic instead of
  panicking. Transitive dependencies are unchanged; no new dependencies or
  duplicate crates.

## 0.6.0-alpha.14 (2027-01-01)

Declarative SVG motion and path animations, generated per-page motion
stylesheets with an inline opt-in, stricter validation and diagnostics across
config/component/expression/manifest boundaries, email design tokens, and
dependency upgrades.

- **SVG motion and path animations:** `<motion as>` accepts lowercase SVG
  targets (`svg`, `g`, `path`, `circle`, `ellipse`, `line`, `polyline`,
  `polygon`, `rect`, `text`, …) and forwards a fixed SVG
  geometry/presentation/accessibility attribute allowlist only when `as`
  statically targets an SVG element; SVG attributes on non-SVG or dynamic
  targets and unsupported attributes report located diagnostics. `pathDraw`
  draws or erases a stroke with normalized `pathLength="1"` +
  `stroke-dasharray`/`stroke-dashoffset` (`from`/`to` progress `0..1`), and
  `pathFollow` moves an element along a validated SVG path with CSS
  `offset-path: path(…)`/`offset-distance`. Both presets ship in a tree-shaken
  `path` runtime feature, emit deterministic SSR/client attributes and
  declarations (the client patcher creates SVG-namespace elements), respect
  reduced motion and no-JS safety styles, and report a located deferred-slice
  diagnostic for `pathMorph`. TSX authoring types declare `MotionPathDraw` and
  `MotionPathFollow`; motion bundles, budgets, the components/islands/README
  docs, and the gallery `svg-motion-card` fixture cover the new surface.
- **Motion style delivery modes:** `insular.json` accepts `motion.styles` as a
  typed enum with default `"stylesheet"` and explicit `"inline"` opt-in;
  invalid shapes or values report located `motion.styles` diagnostics.
  Stylesheet mode emits `data-insular-motion-style="<fnv1a64 id>"` with no
  motion `style=` attribute, leaves caller `style` untouched, and the static
  build emits a sorted, deduped, content-hashed `motion-<hash>.css` linked
  first in `<head>` (omitted when a page has no motion declarations; 2 KiB
  asset budget). `ViewEngine` page/content/file rendering and gallery previews
  emit per-response `<style data-insular-motion-rules>`; generated HTML island
  views and TSX client modules select inline mode when configured. Inline mode
  preserves merged inline declarations as the documented CSS-05 exception, and
  the runtime applies initial declarations inline on mount so bridge/SSR
  fragments without a matching rule start correctly.
- **Stricter validation and diagnostics:** the expression lexer rejects
  overflowing or non-finite numeric literals (integers outside `i64`, floats
  that are not finite) with a lex error instead of zero; invalid
  `card.config.json` files (malformed JSON, unreadable files, wrong types,
  unknown keys, unknown scope) report every finding as a located diagnostic
  instead of silently falling back to global scope; `insular.json` validation
  collects every finding in one pass in deterministic key order; component
  manifests validate all fields and entries in one pass naming each field
  (with shared parsing and deterministic escaped serialization); malformed or
  non-object gallery preview JSON reports diagnostics naming the file instead
  of rendering empty props; the LSP loads `insular.json` through the validated
  config parser and reports config errors as diagnostics naming the offending
  key; `insular test` propagates snapshot write failures, names the path, and
  exits non-zero.
- **Dev server, gallery, and watcher:** dev build failures use a dedicated
  `build-error` SSE event so dropped or reconnecting SSE connections do not
  show the overlay as a build failure, payloads are guarded against
  missing/non-string values, and the overlay writes diagnostics with DOM
  `textContent` so template text is never interpreted as HTML. Watcher creation
  or path-registration failures in `insular dev` and `insular gallery` report
  the path and exit non-zero (the embeddable API returns `DevError::Watcher`).
- **Salt runtime validation:** every built-in Salt action validates parsed
  binding arguments at the runtime boundary; invalid bindings log one
  `insular: <action>: ...` error naming the action and every bad argument and
  perform no DOM mutation, fetch, or event dispatch. Required strings must be
  non-empty, targets must be selector strings/arrays/scope targets or omitted
  where allowed, optional values are type-checked, and `toggle-exclusive`
  keeps its existing item-toggle behavior for an invalid group. The worst-case
  Salt bundle budget is now 22 KiB raw / 12 KiB gzip.
- **Email tokens and escaping:** `insular-email` defines a named color,
  spacing, type, radius, border, and layout token table and renders built-in
  `email-*` components and the boilerplate body style from it; built-in
  templates reference tokens as `[[token:name]]`, with unknown or unterminated
  placeholders failing load. `color.divider` changes from `#dddddd` to
  `#8c8c8c` for 3:1 contrast on the white surface, and inline email styles are
  the documented CSS-05 exception. The resolved email document `<title>` is
  escaped as text before insertion, so a title containing markup cannot inject
  raw HTML.
- **Determinism and library purity:** `insular convert colors` walks directory
  inputs in sorted order (file name, tie-broken by full path) so output and
  writes are deterministic. The home directory is injected into output
  validation through `BuildOptions.home` / `DevOptions.home`; the CLI reads
  `HOME` once and the library never reads the environment during a build
  (`None` disables only the home-directory guard).
- **Dependencies and docs:** `insular-cli` component fetching migrates from
  `ureq` 2 to `ureq` 3.6.1 (removing the `webpki-roots` duplicate);
  `oxc_*` upgrades from `=0.96.0` to `=0.164.0`, `notify` upgrades from 7 to
  9.0.1, and deprecated `serde_yaml` 0.9 is replaced by `yaml_serde` 0.10.7
  (dropping the `instant` and `unsafe-libyaml` audit warnings), while `tower-lsp` 0.20 /
  `lsp-types` 0.94 stay deferred with rationale in
  `research/dependency-upgrades.md`. The upgraded `oxc` parser rejects empty
  JSX attribute expressions (`prop={}` / `prop={/* comment */}`) as parse
  errors while empty JSX child expressions remain valid. Dependency allowlist,
  duplicate-crate review, and user docs/READMEs are updated for all of the
  above, including the new `0.6.0-alpha.14` install snippets.

## 0.6.0-alpha.13 (2027-01-01)

Scoped component/content imports, TSX pages and layouts, TSX email authoring,
typed HTML prop sidecars, a dependency refresh and bridge/docs coverage.

- **Scoped MDX imports and content helper:** MDX import declarations accept
  `@insular/components/<path>` and `@insular/content/<path>`, resolved against
  the site components root or content root independent of the MDX file's
  location; component targets include `.html`/`.svg`/`.tsx`/`.md`/`.mdx`,
  content targets are `.md`/`.mdx` only, nested paths are allowed, and
  missing/unsupported/escaping targets or missing roots report located
  diagnostics. HTML imports accept `{{ content('path.md') }}` as an import
  helper mirroring `{{ components('...') }}` (alias or content-root relative,
  `.md`/`.mdx` only, never a general expression function). Relative imports and
  bare-package rejection are unchanged.
- **TSX pages and layouts:** `pages/**/*.tsx` export `definePage` and
  `layouts/*.tsx` export `defineLayout` from `@insular/runtime` (named or
  default export). `defaults` merge below `site`/`data/*`/sidecar/`page`;
  pages are fragments by default while `document: true` emits a full document
  and rejects layouts; layouts expose default/named `<slot>` definitions and
  TSX pages fill them with `<template slot="name">`. Sidecars and dynamic
  `[param].tsx` routes match HTML rules; `.html` wins over `.tsx` for the same
  stem with a stderr warning; pages/layouts are stateless while imported
  components, islands, salt/bridge and motion work through the template
  pipeline. Site check/build, ViewEngine, LSP, authoring types and `insular
  test` cover TSX pages/layouts; no `out/tsx/` artifacts are emitted for them.
- **TSX email authoring:** `insular-email` accepts static `.tsx` templates and
  components using `defineEmail` from `@insular/email`; built-in `email-*`
  components work directly or as `@insular/email` named imports; local
  `.tsx`/`.html`/`.json` imports, props, slots, conditionals and `.map()` lists
  are supported. The email-safe validator rejects controls/web-only elements,
  islands, salt/bridge, event handlers, unsupported descriptors and value
  imports with located diagnostics. `EmailTemplate::load/render` and `insular
  email render` accept `.tsx`, and new `insular email types` emits ambient
  `@insular/email` declarations; existing HTML email behavior and sanitization
  are unchanged.
- **Typed HTML component props (`types.ts`):** optional type-only `Props`
  sidecars (`<name>.types.ts` for flat components; `types.ts` for directory and
  versioned components). `insular check`/LSP/test-runner extract prop metadata
  with oxc, validate template and TSX child props and fixture presets, emit
  `<name>.d.html.ts` editor declarations, and reject value imports/exports or
  invalid `Props` with located diagnostics; absent sidecars stay permissive.
  `component package` validates and copies/hashes the sidecar into version
  manifests, `add`/`update`/`downgrade` install/verify it, and `clone` fetches
  or normalizes it.
- **Dependencies and docs:** `mrk-css` updated to 0.3.0 (CSS scoping maps
  `parse_stylesheet_fallible` errors via Display; `mrk-style` is not a
  dependency of insular); added a dedicated bridge guide
  (`docs/bridge.md`) with README Bridge feature/section and corrected stale Salt
  action lists (removed unsupported `delete`/`patch`/`stream` claims); corrected
  TSX tag-naming docs to distinguish required static `defineComponent({ name })`
  from HTML/SVG/directory stems; updated distribution layouts for HTML/TSX
  components and typed sidecars; README and docs updated for scoped imports,
  TSX pages/layouts, TSX email and typed HTML props.

## 0.6.0-alpha.12 (2026-12-31)

Declarative TSX bindings, effects and lifecycle, component VNodes, motion
components, a Rust-only TSX toolchain, MDX interop, and a smaller per-usage
runtime.

- **Declarative TSX bindings and state:** ternary, array and object literals in
  template expressions with sorted-key compact JSON attributes and Vue-style
  class normalization; wrapper-free multi-root fragment islands using
  `<!--insular-island-->` range markers; server-rendered island state seeding;
  and component VNodes composing imported TSX/HTML/SVG children with
  descriptor-identity patching, instance-owned `state` props, recursive
  attribute forwarding, lexical child-import rewriting, and nested-island skip
  on swaps.
- **Transition effects, lifecycle, events and channels:** transitions may
  return `{ state, effects }` or `{ bridge, effects }` with declarative focus,
  scroll, timer, animation-end, bridge form, history, storage, emit and
  broadcast effects shared by generated islands and host-mounted TSX components;
  lifecycle hooks (`mount`, `updated`, `unmount`) with stacked cleanup; delegated
  events with CustomEvent-only `detail` and salt-reserved event rejection;
  module-scoped `subscribe`/`publish` channels; reduced-motion effect timing;
  live form-field encoding; and zero-delay reduced-motion timers.
- **Declarative motion:** built-in `<motion>`/`<Motion>` components with
  deterministic SSR config and initial style, shared SSR/client forwarding
  whitelist with located diagnostics, tween (WAAPI or JS frame fallback),
  spring physics, hover/tap/focus gestures, exit presence hook, variants,
  stagger, and reduced-motion/no-JS safety; tree-shaken per-page
  `motion-<hash>.js` bundles.
- **Rust-only TSX toolchain:** `insular check`, `build`, `test` and the LSP
  lower, evaluate and type-check TSX entirely in Rust without Node.js, Deno,
  npm, tsc or `node_modules`; explicit module-resolution boundaries, a
  deterministic step-budgeted evaluator, semantic checks for Props/state/
  transitions/render tags, and generated authoring declarations.
- **MDX interop:** `.mdx` content pages lower through a Rust scanner/lowerer
  with source-mapped diagnostics; `.md`/`.mdx` documents import as
  server-rendered components from HTML, markdown and TSX with props, slots,
  frontmatter defaults and tag mapping; test runner, LSP and authoring types
  cover markdown/MDX components.
- **Runtime size and loading:** `dist/*.js` is minified and identifier-mangled
  at Rust build time with oxc; generated islands/TSX modules rewrite
  `@insular/runtime` named imports to direct module files so pages load only
  their dependency closure while the full barrel/import map stays as fallback.
  Full runtime is 37,970 B raw / 15,149 B gzip (38 KiB / 15 KiB caps), HTML
  island 27,429 B / 10,837 B, TSX island 36,699 B / 14,556 B, motion modules
  11,686 B / 5,040 B.
- **Island and diagnostics correctness:** all islands declared in analyzed
  templates are emitted (including conditional/runtime-only invocations) with
  `BuildReport.islands`; island components require an element root; per-parent
  range-marker scanning and range-root attribute contract; TSX motion analysis
  errors carry located diagnostics; JS bundle scanner regex/division and UTF-8
  hardening; usage-report fixture closure; and component VNode/import hardening.
- **Docs and repository:** `PLAN.md` slimmed to an architecture/spec charter,
  decision ledger and deferred-ideas list, with trailchart owning tasks/evidence
  and the dependency allowlist moved to `plan/architecture.md`; user docs
  restored and updated for TSX, MDX, motion and runtime behavior;
  `plan/milestones.md` kept as a historical archive; Git hooks run
  `snagsniffer check` before commits and `snagsniffer history` on pushed commit
  ranges before publishing.

## 0.6.0-alpha.11 (2026-12-30)

Salt no longer parses bindings that belong to TSX island components.

- **Island-owned salt bindings:** Salt usage collection ignores compact TSX
  bindings (an action list without `m`/`f`) inside `data-insular-island`
  subtrees, and the Salt runtime silently skips those bindings on mount while
  still running canonical `m`/`f` bindings in HTML-component islands. TSX
  island transitions keep using their compact salt bindings without Salt
  logging invalid binding errors, and pages whose only salt attributes belong
  to islands no longer ship a Salt bundle. Bridge link, bridge form, and bridge
  stream attributes inside islands remain collected for the bridge runtime.
- **HTML usage scanner:** rendered HTML usage is parsed through
  `mrk_parse_html` before collecting actions, modifiers, scopes, and bridge
  features; malformed fragments report no usage.

## 0.6.0-alpha.10 (2026-12-30)

TSX components can be packaged, added, cloned, and rendered as versioned
components.

- **TSX packaging and cloning:** `insular component package` copies
  `<name>.tsx` into `dist/v<version>/` with hashes, and `insular component
  clone` fetches the root `<name>.tsx` source (renaming it with `--as`), so TSX
  components install from URLs and git repositories through `component add`.
- **Versioned TSX components:** manifest-backed component imports and the
  `:version` directive resolve root or `dist/v<version>/` `.tsx` sources
  through their precompiled templates, including initial state props; site
  builds keep versioned TSX copies out of standalone `tsx/` artifacts.
- **Documentation:** the README and component/distribution guides document TSX
  components, `@insular/runtime` authoring imports, editor-visible types, and
  TSX packaging, adding, cloning, and versioned imports.

## 0.6.0-alpha.9 (2026-12-30)

- **All declared islands emitted:** island assets are now planned from the
  union of islands rendered on static pages and island definitions discovered in
  the analyzed template graph. An island invocation behind a conditional or
  runtime-only state that the static page fixture does not render still gets its
  module under `dist/islands/`, and the build report counts emitted islands.
  Pages without the rendered island marker keep their scripts unchanged.
- **TSX authoring types:** `insular check` and `insular build` generate
  `.insular/runtime.d.ts` and `.insular/components.d.ts` and, when the site has
  no `tsconfig.json`, write one mapping `@insular/runtime` to those
  declarations. TSX components can import `defineComponent` and `state` from
  `@insular/runtime` with editor-visible types.

## 0.6.0-alpha.8 (2026-12-30)

TSX components can declare island invocations and drive their client
transitions in place.

- **TSX island invocations:** an `island="name"` JSX attribute on an imported
  component lowers to `:island="name"` so the build emits and mounts that
  component's island module.
- **Component-root islands:** island modules hydrate and patch a root already
  stamped with `data-insular-component` in place instead of nesting a second
  root, and TSX island modules drop a component's own default export before
  exporting the runtime module contract.
- **Keyboard transitions:** island and TSX component runtimes delegate
  `keydown` salt bindings and forward the key on the transition event.
- **Salt bundle filtering:** generated salt bundles ignore action, modifier and
  scope names owned by TSX island transitions instead of emitting references
  to undefined functions.

## 0.6.0-alpha.7 (2026-12-30)

TSX template lowering can now express markup composed from existing HTML
components, sibling root elements and template-literal attributes.

- **Child component imports:** default-imported relative `.html` and `.tsx`
  components in TSX sources lower to lowercase Insular tags with generated
  `<link rel="insular-import">` entries; unimported uppercase component tags
  report a template diagnostic.
- **Fragments and template literals:** JSX fragment roots and nested fragments
  lower to their concatenated roots, and template literals in attributes and
  children lower to escaped static chunks plus `{{ expression }}` interpolations.
- **TSX sibling component assets:** `.tsx` component stems strip the extension
  when planning sibling CSS/JavaScript assets, matching emitted component URLs.

## 0.6.0-alpha.6 (2026-12-30)

Stateful TSX components render their declared initial state in built sites and
runtime views, not only in component test fixtures.

- **TSX initial state propagation:** precompiled TSX component definitions carry
  `manifest.state.initial` as default `state` props during page and fragment
  rendering; an explicitly passed invocation `state` wins. `Site::load`
  registers the initial state on its precompiled aliases, and runtime hosts can
  do the same through `Aliases::with_precompiled_state`.
- **Template literal conversion:** `TsxValue::to_template_value` converts all
  JSON literal kinds (null, boolean, integer/float number, string, array and
  object) into template `Value`s for initial-state rendering.

## 0.6.0-alpha.5 (2026-12-30)

Declarative TSX components compile into Insular templates and islands, JSON
data can be imported into TSX and HTML components, and the island runtime gains
keyed diffing, focus management and delegated salt/bridge handling.

- **Declarative TSX components:** author components in TSX with
  `defineComponent({ name, state, transitions, render })` and
  `state<State>()({ initial, variants })`. The `site::tsx` pipeline extracts
  static manifests, lowers components to ESM JavaScript and Insular HTML
  templates (props, state paths, conditionals, `.map()` loops, class arrays,
  static salt/bridge attributes), and compiles discovered
  `components/**/*.tsx` files into `tsx/<name>.{js,html,island.js}` and
  `tsx/components.json` during check, build and dev.
- **TSX imports and islands:** `<link rel="insular-import" href="…tsx">` resolves
  through build-time precompiled templates, TSX components can be used from
  pages and other templates, `:island` pages emit compiled island modules, and
  `insular test` renders fixture snapshots for the initial state and each
  declared state variant.
- **JSON data imports:** TSX components can import relative `.json` files
  (default, named, namespace and side-effect forms); values are validated,
  inlined during lowering, exposed in generated literal types in
  `components.json` and resolved in server templates. HTML templates gain
  `json(path, key)` for site-root-relative JSON lookups with caching and
  missing/invalid diagnostics; absolute and parent-traversing paths are
  rejected.
- **Island runtime maturity:** keyed DOM diffing preserves focus and text
  selection, focus trap and scroll/drag helpers, delegated salt and bridge
  payloads, CSRF-safe bridge form submissions, hydrate-mismatch diagnostics and
  TSX auto-mounting. New runtime modules ship in the embedded bundle with
  updated raw/gzip budgets.
- **Release hardening:** component names are validated before output paths are
  built, `components.json` records components-relative source labels for
  reproducible builds, TSX lowering rejects invalid map callbacks and
  namespace syntax, and salt/bridge JSON attributes escape HTML-significant
  characters.

## 0.6.0-alpha.4 (2026-12-29)

Runtime-host APIs without the `site` feature, a library dev watcher, new salt
actions with bridge link history, and `.svg` files as components.

- **Runtime-host APIs without `site`:** `insular::view_engine::{metadata_from_nodes,
  metadata_from_html}` and `insular::salt_assets::{collect_usage,
  collect_usage_from_nodes, bundle_name, generate_bundle, inject_salt_script,
  inject_salt_script_nodes}` expose render metadata and salt bundle generation
  to hosts built with `default-features = false`; `RenderMetadata::merge` unions
  the `bridge_links` and `bridge_stream` fields.
  `insular::component_assets::{plan_template_assets, plan_page_assets,
  resolve_component_assets, component_js_url, component_css_url}` plans component
  client assets through the same code the static build uses.
- **TypeScript component siblings:** `ComponentEntry` carries
  `script: Option<SiblingJs>` (`.ts` wins over `.js`, with a warning when both
  exist) instead of `js_path`; `resolve_sibling_assets` is shared by islands,
  components and component assets. Host code reading `ComponentEntry::js_path`
  needs updating.
- **Library dev watcher and `insular dev --no-serve`:**
  `insular::dev::{watch, DevWatch, DevOptions, BuildEvent, BuildFailure}`
  (behind the `watch` feature, pulled in by `site`) runs the initial build and
  the debounced rebuild loop for embedders; `insular dev --no-serve` runs that
  loop from the CLI without binding a port.
- **Salt:** new actions `toggle-exclusive(group, target, className)` for
  single-open groups, `set-attr(target, name, value, off?)`, and
  `set-url(url, mode)` / `set-url(target, attr, mode)` (`replace` or `push`,
  static arguments only). `:bridge` config accepts `history` as `push` (default
  for links), `replace` or `none` (default for forms): the URL changes only after
  a successful swap, the target and swap are recorded in `history.state`, and
  `popstate` re-requests the current URL with the bridge header. Worst-case
  bundle budgets rise to 34816 bytes raw / 16384 gzip.
- **`.svg` files as components:**
  `<link rel="insular-import" href="{{ components('icons/arrow.svg') }}">` (and
  alias, relative and `as=` forms) imports an `.svg` file as a component named
  by its file stem. SVG bodies are ordinary templates (props, `{{ … }}`
  interpolation in text and attributes, `:if`/`:else`, `:each`), keep SVG name
  casing and paired empty elements, accept a design tool's XML prolog,
  DOCTYPE/comment header, BOM and `xmlns`, and must resolve to a single `<svg>`
  root, which renders inline with forwarded attributes and the component stamp.
  Discovery lists `<name>.svg` flat files and plain subdirectories; when both
  `<name>.html` and `<name>.svg` exist, `.html` wins with a warning. Any other
  extension stays an unknown-component error.
- **Docs:** `components.md` gains an "SVG components" section; `view-engine.md`,
  `dev.md` and `salt.md` document the host APIs, the dev watcher and the new
  actions.

## 0.6.0-alpha.3 (2026-12-26)

Components in markdown content pages, a `site` Cargo feature gate, and markdown
support in the language server.

- **Components in markdown content pages:** `content/**/*.md` files can import
  and use Insular components with the same raw HTML syntax as HTML pages —
  props, slots, `:if`/`:each`, islands, salt bindings, and asset links. Code
  spans and blocks stay literal, and diagnostics point at the markdown line.
- **`{{ components('...') }}` import helper:**
  `<link rel="insular-import" href="{{ components('card/card.html') }}">`
  resolves against the site's `components/` directory (or an alias) at analysis
  time, in pages, layouts, components, markdown content, `insular check`,
  `ViewEngine`, and the LSP. Relative hrefs and bare aliases keep working.
- **`site` Cargo feature:** the static-site pipeline now lives behind the
  default `site` feature of `insular`; `default-features = false` keeps
  `ViewEngine`, `Template`, and the `mrk` re-exports.
- **Markdown in the LSP:** `insular-lsp` analyzes `content/**/*.md` files for
  diagnostics, go-to-definition, and prop completion.
- **Slots:** a component that declares only named slots accepts whitespace and
  comments between its tags; any other default content still reports
  `component <name> has no default <slot>`.
- **Docs:** new "Components in markdown" guide; the import helper, markdown LSP
  support, and the `site` feature are documented across the README and guides.

## 0.6.0-alpha.2 (2026-12-23)

Documentation-only release: removed private GitLab remote, group/user names,
Forgejo host, private mail domain, and local home-path references from tracked
docs, guides, and cards. Source code and API are identical to 0.6.0-alpha.1.

## 0.6.0-alpha.1 (2026-12-21)

First public alpha release on crates.io (`insular`, `insular-core`,
`insular-macros`, `insular-email`, `insular-lsp`, and `insular-cli`).

- Static-site generator over `.html` pages, layouts, and components, with
  islands, Salt interactivity, and `ViewEngine` backend rendering.
- Typed Rust builders via `insular::components!`.
- Generic `DESIGN.md` token parsing through `design-md` 0.2.0.
- TypeScript runtime and salt packages embedded inside the `insular` crate so
  the published package is self-contained.
- Per-crate README/LICENSE metadata, GitHub Actions CI, and updated
  documentation.
