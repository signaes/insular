# Changelog

All notable changes to insular are recorded here. Releases are pre-release
alpha versions until 1.0.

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
