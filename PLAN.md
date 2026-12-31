# insular — Plan

**Status:** M3 done; M4 T4.4 paused; M5/M6 done; M8 done; `insular gallery` shadcn POC hydrates islands; `insular test` added; versioned components + `insular component add`/`package` done; `insular component generate` done; TypeScript component/island siblings transpiled to JavaScript at build/package time; M9/M10/M11/M12/M13/M14/M15/M16 done; M17 (Path 2 — Rust backend integration) done; M18 (markdown/collections in ViewEngine) done; M19 (islands/salt in dynamic backend responses) done; M20 done; M21 done; M22 done; **M23 done** (`insular-email` crate, built-in email components, `insular email render` feature-gated CLI); **M24 done** (modularize files over 200 lines into smaller modules for readability).
**Date:** 2026-12-30 (revision 56 — release 0.6.0-alpha.11).
**Current milestone:** M24 done — modularize large source files.
**Repo state:** workspace with `crates/insular-core`, `crates/insular`, `crates/insular-cli`, `crates/insular-email`; all external sibling dependencies resolve from crates.io.
**Release status:** alpha / active development — current public release `0.6.0-alpha.11`; APIs and formats may change before 1.0.

This file is the contract and index for what `insular` is, what was decided, and how to resume the work. Detailed specifications live in the `plan/` directory. Any agent picking this up should read this file end to end, then follow the links into `plan/` before writing code.

---


## Detailed specifications

The following sections live in the `plan/` directory:

- [4. Authoring format](./plan/authoring-format.md)
- [5. Rust API](./plan/rust-api.md)
- [6. Architecture](./plan/architecture.md)
- [7. Static sites and CLI](./plan/cli.md)
- [8. Testing strategy](./plan/testing.md)
- [9. Contract and acceptance criteria](./plan/contract.md)
- [10. Milestones and tickets](./plan/milestones.md)
- [Design system and tokens](./plan/design-system.md)
- [16. Worked example (target behavior)](./plan/worked-example.md)
- [Appendix A — Syntax quick reference](./plan/syntax-reference.md)
- [Appendix B — Error message format](./plan/error-format.md)
- [19. Salt — lightweight client-only interactivity](./plan/salt.md)

## 1. Destination


`insular` is an **HTML component library for Rust**, delivered in two steps.

**v0.1 — static-site generator.** You author pages, layouts, and components as plain `.html` files. `insular build` reads `pages/`, `layouts/`, `data/`, and `static/`, renders every page through the component interpreter, and writes a static site to `dist/`. No Rust code is generated; the site is the deliverable.

**v0.2 — typed Rust builders.** A proc macro compiles the same `.html` files into typed builders that emit `mrk::Node` trees, so the components can also be rendered from inside a Rust application (an axum server, a CLI, a PDF pipeline). The interpreter and the generated code must render byte-identical output.

The name is deliberate: components are **islands** of markup. v0.1 ships a lightweight client runtime for islands (Elm-style `init`/`update`/`view`) and a sprinkle interactivity layer (Salt) for non-island markup. 0.2 renders the same components from Rust code.

### One-sentence pitch

> Write HTML in `.html` files, compose it with components, and build a static site; later, render the same components from Rust.

### Why this exists

- HTML belongs in `.html` files, not in Rust macros.
- Rust apps need a strong, typed hand-off between application data and markup.
- CSS and JavaScript should stay out of the component layer.
- The existing `mrk` crate already owns the markup data model; `insular` should not duplicate it.

---

## 2. Scope


### Scope ON for v0.1 (static sites)

| Area | Included |
|---|---|
| Authoring | `.html` pages, layouts, and components; relative imports; custom-element tags |
| Composition | Default + named slots with fallback content, fragments, multiple roots |
| Data | Page sidecars (`pages/about.json`), `data/*.json`, `collections/`, `content/*.md`, `site` config object, untyped `Value` tree |
| Directives | `:each`, `:if`, `:else-if`, `:else`, `:html`, `:island` |
| Interpolation | `{{ expr }}` in text and attribute values |
| Layouts | `layouts/<name>.html` wrapping page content through slots |
| Routing | Static pages plus dynamic `[param]` pages driven by a JSON sidecar |
| Output | A static site: HTML pages, pretty URLs, hashed `static/` assets, `sitemap.xml`, `robots.txt` |
| Safety | Escaped-by-default output; explicit `:html` raw escape hatch |
| Checking | `prop_check: "strict"` page prop validation; `file:line:col` diagnostics |
| Tooling | `insular new`, `insular check`, `insular build`, `insular dev`, `insular gallery`, `insular test`, `insular component` (`generate`, `package`, `add`, `clone`, `update`, `downgrade`) |
| Tests | Golden fixtures for the interpreter and for whole-site builds |
| Islands | `:island="name"` emits `data-insular-island` + props; build emits and links the JS runtime, view modules, and salt bundles |
| Theming | CSS-variable token convention; `theme` array in `insular.json`; gallery theme switcher (M10) |

### Scope ON for 0.2 (typed builders)

| Area | Included |
|---|---|
| Codegen | `insular::components!("components" as ui)` proc macro |
| Rust API | Generated builder per component, inferred prop setters, generic `prop()`, slots |
| Output | `Vec<mrk::Node>` + `String` via `mrk::Renderable` |
| Parity | Interpreter and codegen produce byte-identical output for every fixture |
| Rebuilds | `include_str!` tracking plus a documented `build.rs` |

### Scope OFF for v0.1

- JS minification is implemented at Rust build time (decision 195); CSS bundling or minification remains deferred. Component `.css` siblings and `static/` are emitted as-is after hashing.
- JavaScript bundling beyond per-page salt bundles, per-island view modules, and per-usage runtime module imports.
- Typed prop structs generated from declarations. Props are untyped values.
- Scoped slots (callee passing data into caller content).
- Template loops/conditionals in Rust API. Rust builds lists; HTML iterates them.
- Framework-specific response impls (`axum::IntoResponse`, etc.). Stay framework-neutral.
- Web Components / Shadow DOM / custom element registration at runtime. The tags are compile-time only.
- HTML5 error recovery. Malformed input is an error, not silently repaired.
- Template inheritance or includes that are not components. Layouts are a site feature, not a component feature.
- Attribute spreading (`:bind`), class/style binding helpers.
- Client-side routing, forms, validation.
- Codegen in v0.1. The macro arrives in 0.2 on the same analyzer.

### Scope OFF for 0.2 (and later)

- A full JavaScript framework runtime. Islands and salt remain lightweight, opt-in client layers.

### Non-negotiable invariants

1. Output is escaped by default. Only `:html` and `mrk::Node::Raw` produce raw HTML.
2. The core crates never take a hard dependency on third-party libraries.
3. `insular` emits `mrk` types; it does not define a competing markup tree.
4. Component tags are resolved **only** from explicit imports. Everything else is literal HTML.
5. Errors are reported with source location; the interpreter and the macro must never panic on malformed input.
6. Source whitespace is preserved in rendered output.
7. Builds are reproducible: the same inputs produce byte-identical output, in sorted traversal order.
8. A build writes only inside `out`; cleaning `out` is guarded by explicit safety checks.

---

## 3. Vocabulary


| Term | Meaning |
|---|---|
| **Component** | One `.html` file with a filename-derived tag name. Interpreted in v0.1; also compiled to a Rust builder type in 0.2. |
| **Snippet** | A component used purely for structure (no props, no slots). Same mechanism, no special case. |
| **Page** | A `.html` file under `pages/` or a `.md` file under `content/`, rendered to one output document. |
| **Layout** | `layouts/<name>.html`, a component-like wrapper that receives page content through slots. |
| **Content page** | A `.md` file under `content/` with optional YAML frontmatter, parsed to HTML and rendered through a layout. |
| **Site** | A directory with `pages/` (and optionally `layouts/`, `data/`, `static/`, `insular.json`). |
| **Sidecar** | `pages/<stem>.json`, the JSON object of page props. |
| **Data prop** | `data/<stem>.json`, injected on every page and layout under the prop name `<stem>`. |
| **Import** | `<link rel="insular-import" href="./card.html">`, file-scoped, non-cascading. |
| **Invocation** | Using an imported component as a tag: `<card title="Hi">…</card>`. |
| **Prop** | A named value passed to a component. Untyped `Value` at runtime. |
| **Slot** | A hole in a component filled by the caller: `<slot>` (default) or `<slot name="footer">`. |
| **Directive** | A colon-prefixed attribute consumed at compile time (`:each`, `:if`, `:html`, `:island`). |
| **Interpolation** | `{{ expr }}` inside text or an attribute value. |
| **Island** | A component boundary reserved for future JS/TS hydration. |
| **Interpreter** | Runtime parser/renderer used by builds, dev, gallery, and tests. In 0.2 it must match codegen output. |

---

## 11. Decisions log


Do not re-litigate these silently. If reality demands a change, append a new row with the date and reason.

| # | Decision | Choice | Why |
|---|---|---|---|
| 1 | Project type | HTML component library for Rust; v0.1 is a static-site generator | Stated goal |
| 2 | Composition time | v0.1 interprets at build time; 0.2 adds proc-macro codegen | Ships a usable product before the harder codegen |
| 3 | Ecosystem | Start on `mrk` only; evaluate `mrk-components` later | Avoid premature coupling |
| 4 | Prop model | Untyped `Value` tree | Supports nested paths and `:each` |
| 5 | Expression power | Paths + comparisons + boolean + `??` | Enough for conditions, small parser |
| 6 | Slots | Default + named with fallback | Web Components familiarity |
| 7 | Slot fill syntax | `<template slot="name">` | No custom caller tag |
| 8 | Fragment wrapper | `<template>` without `slot` | Groups siblings without a container |
| 9 | Tag resolution | Imported stem = tag; filename = name | Zero config |
| 10 | Special tags | Only explicitly imported ones | Predictable, HTML-first |
| 11 | Rust API (0.2) | Generated builder type with inferred setters | Discoverable, typed hand-off |
| 12 | Forwarding | `class`/`id`/`style`/`data-*`/`aria-*` | Vue-like ergonomics |
| 13 | Multiple roots | Allowed; forward to each | Real templates need it |
| 14 | Interpolation | `{{ expr }}` | Familiar and unambiguous |
| 15 | Escaping | Escape by default; `:html` for raw | Safety |
| 16 | Whitespace | Preserve source | Predictable snapshots |
| 17 | Assets | ~~`static/` copied verbatim; no bundling, hashing, or manifest~~ superseded by 117 | Ship a site without owning the asset pipeline |
| 18 | Islands | `:island="name"` → `data-insular-island` + JSON `data-insular-props` | Phase-2 bridge without rewriting |
| 19 | Dev server | `insular dev` for sites; `insular gallery` for the component gallery | Two distinct jobs, one binary |
| 20 | Crate layout | ~~Workspace: `insular`, `insular-macros`, `insular-cli`~~ superseded by 34 | Clean boundaries |
| 21 | Dependencies | No third-party deps in `insular-core`, `insular`, or `mrk-html` (`mrk-html` uses first-party `mrk` only); `proc-macro2`/`quote` in macros (0.2); free in CLI. Updated by 92 for `oxc_*` in `insular` | Supply-chain discipline |
| 22 | Parser source | Extract `mrk-html` from `mrk-pdf`, migrate `mrk-pdf` | One parser |
| 23 | Errors | `file:line:col` diagnostic from the analyzer, rendered by the CLI | Stable Rust cannot point a proc-macro span into `.html` |
| 24 | MSRV | 1.88, edition 2024 | Matches ecosystem |
| 25 | License | MIT | Matches ecosystem |
| 26 | Public target | Published crates with docs and semver | Maintained library |
| 27 | Directive namespace | Colon-prefixed (`:html`) | Unambiguous, greppable as template syntax |
| 28 | `:each` syntax | Vue-style `in`, optional `(item, index)` | User's choice |
| 29 | Prop inference (0.2) | Scan expressions; emit setters; exclude `each` bindings | DX without declarations |
| 30 | Missing attribute values | Null/false omit; true is bare | Correct HTML semantics |
| 31 | Import syntax | `<link rel="insular-import" href="…">` | Void element; spec-legal metadata content; `rel` namespacing leaves real links literal |
| 32 | Import whitespace | Whole import line removed; sharing a line with content is an error | Rendered whitespace stays independent of import placement |
| 33 | v0.1 product (2026-11-04) | Static-site generator over the same `.html` components; Rust builders move to 0.2 | A shippable product now; codegen later on the same analyzer |
| 34 | Crate graph (2026-11-04) | `insular-core` (model/analyzer/interpreter), `insular` (facade + `Site`), `insular-cli`; `insular-macros` joins in 0.2 | `insular-macros` cannot depend on a crate that re-exports it |
| 35 | Integer conversions (2026-11-04) | `From` for `i8`–`i64`/`isize`/`u8`–`u32`; `TryFrom<u64>`/`TryFrom<usize>`; no `From<usize>` | `usize::MAX > i64::MAX`; a lossless `From` cannot exist |
| 36 | Site config (2026-11-04) | `insular.json`: `site`, `out`, `layout`, `url_style`, `prop_check`; unknown keys are errors | Typo-safe, no hidden behavior |
| 37 | Page props (2026-11-04) | Merge `site` < `data/<stem>.json` < sidecar; inject `page`; `site`/`page` reserved | One predictable bag for page and layout |
| 38 | `page` object (2026-11-04) | `{ path, url }`; `path` is root-relative with `/`; `url` includes `site.base_url` | Canonical links and stable identity |
| 39 | Layout override (2026-11-04) | Sidecar `"layout"` wins; `null` opts out; absent inherits the config default | Per-page control without a second flag |
| 40 | URL style (2026-11-04) | `pretty` (default) or `file`; `404.html` keeps its name; collisions are errors | Host-friendly defaults, no silent overwrite |
| 41 | Data files (2026-11-04) | `data/<stem>.json` where `<stem>` is an identifier; visible to pages and layouts, not components | Explicit passing stays the component contract |
| 42 | Prop checking (2026-11-04) | `strict` by default; `null` counts as supplied; components are always lenient | Catches page typos without breaking component reuse |
| 43 | Clean safety (2026-11-04) | Clean `out` by default; refuse site root/parent, outside root, `.git`, filesystem root/home; `--no-clean` | Destructive defaults need guards |
| 44 | Site model location (2026-11-04) | `insular::Site`; the CLI only parses args, prints, watches, and serves | Whole-site builds are testable in-process |
| 45 | CLI defaults (2026-11-04) | `insular new` scaffolds a site; `dev` port 4000; `gallery` port 4002 | One obvious path from zero to a served site |
| 46 | Generation model (2026-11-04) | Pages/layouts/components are distinct modes: pages reject `<slot>`, full documents reject layouts | Each file has one clear contract |
| 47 | Release order (2026-11-04) | `mrk-html` → `insular-core` → `insular`; `insular-cli` is unpublished; path deps carry `version` | crates.io resolves each dependency when published |
| 48 | Deferred to 0.2 (2026-11-04) | `from_parts`, the parity harness, and `insular-macros` | Nothing to compare against in v0.1 |
| 49 | No `build.rs` (2026-11-04) | v0.1 ships no `build.rs`; file tracking arrives with the macro | The interpreter reads files at build time |
| 50 | Parser errors (2026-11-04) | `ParseError { span, message }`; `Display` is `HTML parse error at byte {start}: {message}` | One actionable offset, and the legacy `mrk-pdf` text survives the move |
| 51 | Span semantics (2026-11-04) | Half-open byte offsets; `SourceMap` reports one-based lines and character-based columns, clamping past EOF or mid-codepoint | Byte offsets are cheap to carry; columns should match what an editor shows |
| 52 | Declaration placement (2026-11-04) | `parse_fragment` rejects any `<!…>`/`<?…>` at any depth; `parse_document` allows at most one anywhere | Components are fragments; a document has one doctype |
| 53 | Declaration nodes (2026-11-04) | Every `<!…>`/`<?…>` becomes `Node::Doctype` holding the raw declaration; only `DOCTYPE` is special-cased elsewhere | One node type keeps comments, doctypes, and future processing instructions uniform |
| 54 | Comment conversion (2026-11-04) | `to_mrk` maps a comment to an empty `Raw` node; the legacy `parse` drops it entirely | Preserves "no comments in output" without a competing node kind |
| 55 | Raw-text end tags (2026-11-04) | `<script>`/`<style>` close on an ASCII case-insensitive name followed by whitespace, `/`, or `>` | Matches browser behavior closely enough for embedded JS/CSS |
| 56 | End-of-input recovery (2026-11-04) | Both entry points auto-close elements still open at EOF; they never panic or invent tags | Truncated files still render; every other malformed shape is an error |
| 57 | CLI server deps (2026-11-04) | `insular-cli` `dev`/`gallery` commands are gated behind a `server` feature; workspace `default-members` is the two library crates | Keeps `cargo build --release` light for contributors and consumers who only need the library; full CLI is opt-in via `--features server` |
| 58 | Milestone sequencing (2026-11-05) | M4 T4.4 (publishing) is paused; M5/M6 (0.2 codegen and parity) start now before crates are published | User decision: build the 0.2 typed-builder layer before shipping v0.1 so both render paths ship together |
| 59 | M5/M6 codegen strategy (2026-11-05) | Generated builders embed source via `include_str!` and parse/render through the interpreter at runtime; prop names are still inferred at macro expansion time for typed setters | Guarantees byte-identical parity for all interpreter features immediately while keeping the macro dependency-free of `syn`; full static codegen can be introduced later without changing the public API |
| 60 | `insular gallery` command (2026-11-05) | `insular gallery` replaces `insular preview`; it renders multiple preview variants per component and groups the index by directory | User-requested storybook-style test drive for the whole system; `preview` is removed to avoid two overlapping commands |
| 61 | Remove `insular preview` (2026-11-05) | Delete the `preview` command and its module; keep only `gallery` | User decision: the two commands overlap and `gallery` is the richer, storybook-style viewer |
| 62 | Directory components (2026-11-05) | Components may be `components/<name>.html` or `components/<name>/<name>.html`; flat files take precedence | Co-locate HTML, CSS, and JS behavior per component without breaking existing flat components |
| 63 | Generated island view (2026-11-05) | The HTML template is the source of truth; the build generates `out/islands/<name>.view.js` from it | Avoid checking generated view code into source; match the server render exactly |
| 64 | Island asset layout (2026-11-05) | User-written island module and styles live next to the component as `<name>.js` and `<name>.css`; build copies them to `out/islands/` | Clear, predictable convention for island behavior and styles |
| 65 | Island name vs. component name (2026-11-05) | `:island="<name>"` is an arbitrary island label; `out/islands/<name>.{view.js,js,css}` are named after the island, but the JS/CSS source files are the invoked component's own siblings (e.g., `<card :island="user-card">` uses `components/card.{js,css}`) | Keeps the worked example from v0.1 (`<card :island="user-card">`) valid while still emitting a single set of assets per island boundary |
| 66 | Embedded JS runtime (2026-11-05) | The TypeScript runtime is transpiled into `js/runtime/dist/`, checked in, and embedded into `insular` with `include_str!` so `insular build` has no runtime dependency on Deno/Node | Reproducible builds and no install-time dependency for CLI users; `deno task build` regenerates `dist/` when the TypeScript source changes (superseded by #68) |
| 67 | Component snapshot testing (2026-11-05) | `insular test [components-dir]` discovers `<name>.test.json` fixtures under `components/<name>/tests/` (directory components) or `components/tests/<name>/` (flat components), renders HTML and optional JS view snapshots, and compares them to `<name>.snapshot.{html,js}`; `--update` regenerates baselines | Gives components a built-in regression test that can cover interpreter, generated builders (later), and JS views with the same fixture props; fixtures live in a `tests/` subdir so they don't clutter the component root |
| 68 | Runtime JS toolchain (2026-11-05) | `cargo build` regenerates `js/runtime/dist/` from `js/runtime/src/` using `oxc_transformer` in `crates/insular/build.rs`; runtime tests run under Vitest with a custom `oxc-transform` Vite plugin; `js/runtime/deno.json` is removed | Replaces the Deno transpile and test runner with VoidZero tools (oxc + Vitest) while keeping the checked-in `dist/` fallback and the no-runtime-JS-dependency guarantee for CLI users |
| 69 | Whitespace in `:if`/`:else` chains (2026-11-05) | Whitespace-only text nodes between `:if`, `:else-if`, and `:else` siblings do not reset the branch chain | The server renderer already treats `:if`/`:else` as adjacent branches regardless of formatting whitespace; the analyzer now matches that behavior so real-world formatted templates validate |
| 70 | `:if` on `:each` elements (2026-11-05) | When `:if` and `:each` appear on the same element, the condition is evaluated per iteration inside the loop scope, matching the server renderer | The previous whole-loop guard produced wrong output for conditions referencing the loop local (e.g. `active == tab.id` in shadcn tabs); JS view codegen now mirrors `render_each_item` |
| 71 | Salt name and role (2026-11-05) | Lightweight client-only interactivity layer alongside islands; named "salt" | User-requested architecture round |
| 72 | Salt runtime packaging (2026-11-05) | Standalone `salt.js`; does not import the island runtime; only loaded on pages that use salt | Keeps salt-only pages lean and avoids coupling |
| 73 | Salt attribute namespace (2026-11-05) | All insular-emitted data attributes use `data-insular-*` prefix: `data-insular-island`, `data-insular-props`, `data-insular-salt-*` | Inspectability and future devtools |
| 74 | Island attribute rename (2026-11-05) | `data-insular-island` → `data-insular-island`, `data-insular-props` → `data-insular-props` | Namespace consistency with salt |
| 75 | Salt syntax (2026-11-05) | `@event.modifier[filter1, filter2]="action(arg)"`; modifiers after event, filters always arrays, brackets optional, function-call actions | Familiar, compact, single parser |
| 76 | Salt built-in actions v1 (2026-11-05) | `toggle`, `show`, `hide`, `add-class`, `remove-class`, `send` | Enough for common interactions without scope creep |
| 77 | Salt modifiers v1 (2026-11-05) | `.prevent-default`, `.stop-propagation`, `.stop-immediate-propagation` | Common event control |
| 78 | Salt filters v1 (2026-11-05) | Keys: esc/enter/space/tab/arrows/backspace/del/a-z/0-9; modifiers: ctrl/alt/shift/meta; matched case-insensitively and AND-ed | Minimal useful vocabulary |
| 79 | Salt send payload (2026-11-05) | `{ kind, payload: [...] }`; first argument may be a string selector or array of selectors; targets deduplicated | Uniform message envelope, broadcast support |
| 80 | Salt show/hide semantics (2026-11-05) | `show` removes `hidden` attribute; `hide` sets it | Standard HTML; classes handled by add-class/remove-class |
| 81 | Salt event model (2026-11-05) | Direct per-element listeners; `salt.mount(scope)` scans and binds; island runtime calls it after render | Simple semantics, supports stop-immediate-propagation |
| 82 | Salt module tree (2026-11-05) | Per-feature ESM modules (`actions/*`, `modifiers/*`, `filters/*`) plus `core`; build emits per-page `salt-<hash>.js` bundles containing only the features used on that page | Size budget and clear separation |
| 83 | Salt-island bridge (2026-11-05) | Salt `send` dispatches `CustomEvent('insular:message', { detail: { kind, payload }, bubbles: true })`; islands subscribe via their own `Listen.on` | Native browser events, no runtime coupling |
| 84 | Remove `:text` directive (2026-11-05) | `:text` removed; interpolation (`{{ }}`) covers the same case | Lean-ness audit; reduces directive surface |
| 85 | Salt inside island templates (2026-11-05) | Allowed; salt bindings inside island templates render as `data-insular-salt-*` attributes in the generated view.js; the salt bundle listens for the `insular:render` event to remount after island re-renders | Keeps salt usable inside hydrated islands without runtime imports |
| 86 | Salt filter whitespace (2026-11-05) | Filter lists in `@event[filter1,filter2]` must not contain spaces because they live inside the HTML attribute name parsed by `mrk-html` | Required by the parser; keeps the compact attribute-name syntax |
| 87 | Salt bundle snapshots (2026-11-05) | `insular test` emits `<name>.snapshot.salt.js` for fixtures whose rendered HTML uses salt bindings | Catches regressions in the build-time bundle generator with the same fixture props used for HTML/JS snapshots |
| 88 | Salt size budget (2026-11-05) | Worst-case full salt bundle budget: 12 KiB raw, 5 KiB gzipped; checked by `js/salt/scripts/check-size.sh` | Keeps the standalone salt runtime lean; tree-shaking means real pages are usually smaller |
| 89 | Avoid nested `if` statements (2026-11-05) | Prefer early returns, `match` arms, guard clauses, or small helpers instead of nested `if` blocks | Keeps the happy path left-aligned and readable; recorded in `AGENTS.md` Rust style rules |
| 90 | Code review before publish (2026-11-05) | A final code-review pass is required before any publish or release tag | Catches style regressions (especially nested `if`s), verifies `AGENTS.md` review checklist, and confirms the tree is green |
| 91 | TypeScript component siblings (2026-11-06) | Component and island `.ts` siblings are transpiled to `.js` at build/package time; `.ts` wins over coexisting `.js` with a warning; `insular component generate --ts` emits `.ts` | Lets authors write component behavior in TypeScript while the browser receives only JavaScript |
| 92 | `oxc_transformer` in `insular` (2026-11-06) | `insular` takes `oxc_allocator`, `oxc_codegen`, `oxc_parser`, `oxc_semantic`, `oxc_span`, and `oxc_transformer` (all `=0.96.0`) as normal dependencies | Runtime TypeScript transpilation requires the same toolchain already used by `build.rs`; overrides decision 21's "no third-party deps in `insular`" for this specific case |
| 91 | Per-page salt bundles (2026-11-06) | Build groups pages by salt usage hash and emits one `salt-<hash>.js` per unique usage; pages with no salt load no salt code | Smaller payloads and reproducible, cache-friendly bundle names |
| 92 | Snapshot auto-creation on first run (2026-11-06) | `insular test` creates missing snapshots from current output instead of failing; `--update` remains the way to overwrite existing snapshots | Matches Jest/insta behavior and removes the first-run friction for new fixtures |
| 93 | Salt bridge sublayer (2026-11-06) | `get`, `post`, and `request` are salt actions that perform HTTP requests and swap response HTML into a target; they can be triggered by any salt event | Keeps HTMX-style hypermedia requests inside the existing salt syntax and bundle model |
| 94 | Salt size budget bump (2026-11-06) | Worst-case full salt bundle budget raised from 12 KiB raw / 5 KiB gzipped to 14 KiB raw / 7 KiB gzipped to accommodate the new bridge sublayer | Bridge adds ~4.5 KiB raw and ~2 KiB gzipped; budget still tracked by `js/salt/scripts/check-size.sh` |
| 95 | Salt scope helper (2026-11-06) | `scope(kind, selector?)` is a first-class salt target with kinds `parent`, `closest`, `children`, `siblings`; encoded as `{"_salt_scope":{"kind":"...","selector":"..."}}` and resolved at runtime via a per-kind registry | User-requested architecture round; keeps selector scoping explicit and tree-shakeable |
| 96 | Salt size budget second bump (2026-11-06) | Worst-case full salt bundle budget raised from 14 KiB raw / 7 KiB gzipped to 20 KiB raw / 10 KiB gzipped to accommodate scope helpers and the X-Insular-Bridge header | Scope modules add ~2.9 KiB raw and ~1.4 KiB gzipped; budget still tracked by `js/salt/scripts/check-size.sh` |
| 97 | `--as` flag for `component add`/`clone` (2026-11-06) | `insular component add <source> --as <name>` installs into `components/<name>/` and uses `<name>` in the lock while preserving the original manifest name; `insular component clone <source> --as <name>` renames the fork, its files, and its manifest name | Lets users vendor or fork components under a different local identity without manual renaming |
| 97 | Salt bridge request header (2026-11-06) | Every bridge fetch sends `X-Insular-Bridge: 1`, merged with (and overridable by) custom headers from `request` | Lets backends optimize responses when they know the caller is an Insular bridge request |
| 98 | Versioned components (2026-11-06) | Add `:version` directive and versioned directory-component convention; multiple versions of a component can coexist | Enables `insular component add`/`package` and version pinning without renaming tags |
| 99 | Versioned component local layout (2026-11-06) | Root files (`<name>.html`, `.css`, `.js`) are the development source of truth; `insular component package` copies them to `dist/v<version>/` | Matches remote published layout while keeping local edits simple |
| 100 | Directory imports (2026-11-06) | `<link rel="insular-import" href="./button">` resolves `button/manifest.json` first (versioned), otherwise `button/button.html` (directory component) | Ergonomic imports for both versioned and ordinary directory components |
| 101 | Version resolution (2026-11-06) | `<button>` uses root files when present, otherwise `dist/v<default>/<name>.html` from root manifest; `:version="x.y.z"` uses `dist/vx.y.z/<name>.html` | Development override plus explicit version pinning |
| 102 | Versioned component manifest format (2026-11-06) | Root manifest: `{name, version}`; version manifest: `{name, version, files: {"<file>": "<sha256>"}}` | Self-describing components with hash verification |
| 103 | `insular component package` (2026-11-06) | Copies root files into `dist/v<version>/`, writes version manifest with SHA-256 hashes, updates root manifest `version` | Produces a publishable version from local source files |
| 104 | `insular component add` (2026-11-06) | Downloads a versioned component from URL/local path into `components/<name>/`; verifies SHA-256 hashes; maps remote `v<version>/` to local `dist/v<version>/` | Reusable component vendoring with supply-chain verification |
| 105 | Hash verification behavior (2026-11-06) | `insular component add` skips overwriting when the local version exists and hashes match; errors when the same version exists with a different hash | Immutable versions; safe re-runs; tamper detection |
| 106 | `insular component generate` (2026-11-06) | Scaffolds a directory component by default: `<name>.html`, `.css`, `.js`, `.preview.json`, `tests/default.test.json` | Fast, consistent component creation that matches the directory-component convention |
| 107 | Generate component flags (2026-11-06) | `--flat` creates a flat component; `--no-js`/`--no-css` skip those files; `--island` emits a minimal island JS module | Covers the common scaffolding variants without over-engineering |
| 108 | Component name validation (2026-11-06) | Generated names must not be empty, contain whitespace/path separators, start with `insular-`, or collide with standard HTML elements or reserved names (`slot`, `template`) | Prevents generating unimportable or invalid components |
| 109 | Component command prefix (2026-11-06) | `add`, `package`, `generate`, and `clone` are nested under `insular component`; no flat aliases or deprecations | Groups component lifecycle commands in one namespace; no published users to break |
| 110 | `insular component clone` semantics (2026-11-06) | Clone copies root development files (`<name>.html`, `.css`, `.ts`/`.js`) into `components/<name>/` as an editable fork; no hash verification; no `insular.lock.json` entry; fails if target directory exists | Clone is a writable fork, not a vendored dependency; verification and lock tracking belong to `add` |
| 111 | Design-system token model (2026-11-06) | Site owns primitive and semantic tokens; components own component tokens with semantic fallbacks; W3C DTCG JSON tokens are Phase 2; Phase 1 uses hand-written CSS variables | Lets components be shared via `add`/`clone` without requiring every site to define every component token, while still enabling white-label theming |
| 112 | Nested component naming (2026-11-06) | Tags stay flat by default; explicit namespacing via `alias` attribute on imports and a global `aliases` map in `insular.json`; nested component assets preserve their source directory structure in output URLs | Keeps imports backward compatible while allowing organized design-system folders; avoids magic path-based tags and asset collisions |
| 113 | Component update and downgrade (2026-11-06) | `insular component update <path> [--version]` and `insular component downgrade <path> --version`; `update --all` plans and confirms; both refuse local modifications, verify hashes, and support `--force`; dependents' lock graph edges are migrated to the new version | Safe, auditable lifecycle management for vendored components with explicit downgrade semantics |
| 114 | Path 1 static-site scope expansion (2026-11-06) | v0.1 adds dynamic `[param]` routes with JSON sidecars, data collections, content-hashed static assets, and sitemap/robots generation; Markdown was scope OFF but is re-enabled as M16 (see #118) | Keeps the static-site path competitive; Markdown support is required for real-world content sites |
| 118 | Markdown support scope (2026-11-07) | Markdown and YAML frontmatter are scope ON for v0.1 as M16: `content/*.md` files, CommonMark + tables/strikethrough/tasklists, optional `.md` output, auto-collections from `content/` subdirectories | User-requested content authoring; supports LLM-readable output and blog-style collections without JSON sidecars |
| 115 | Dynamic route data source (2026-11-06) | The sidecar is a JSON array of `{ params, props? }` entries next to the template; collections are optional and can drive routes via a future shorthand | No frontmatter or JS build step is required for dynamic pages |
| 116 | `site.url` location (2026-11-06) | `site.url` lives inside the existing `site` prop bag in `insular.json`; sitemap/robots use it and skip generation when absent | Reuses the existing config object instead of adding a new top-level key |
| 117 | Asset hashing scope (2026-11-06) | All `static/` files are content-hashed; references are rewritten in rendered HTML, component CSS siblings, and component JS siblings; `dist/assets.json` records the mapping; `static()`, `components()`, and `root()` path helpers resolve at build time | Cache-friendly assets without changing the authoring model |
| 119 | Path 2 pages-as-views (2026-11-07) | Path 2 (M17) supports rendering `pages/` templates as backend views, with props supplied at request time and `layouts/` respected; page sidecars and dynamic routes are excluded because the backend owns routing and data | User-requested backend integration: endpoints return rendered pages with a props bag |
| 120 | Component-fragment header and salt sugar (2026-11-07) | Bridge requests for component fragments use `X-Insular-Component: true`; salt provides `get.component`, `post.component`, and `put.component` shortcuts; the island runtime auto-remounts new `[data-insular-island]` roots on `insular:render` | Clear naming, shorter syntax, and first-class hydration for swapped-in partials |
| 121 | `bridge-links` default scope (2026-11-07) | Opt-in per element with `:bridge` on `<a>` and `<form>`; a global intercept mode may be added later via config or body attribute | Safe default that never breaks external links or form semantics unexpectedly |
| 122 | Image source directory (2026-11-07) | Source images live in `assets/images/`; optimized variants are emitted to `dist/static/images/` and referenced with `asset('images/...')` | Clear separation between processed assets and verbatim `static/` files |
| 123 | Image output formats (2026-11-07) | JPEG/PNG variants are always generated; WebP and AVIF fallbacks are opt-in via `insular.json` `images.formats` because of build cost | Modern formats without mandating heavy native dependencies for every site |
| 124 | `view-transitions` behavior (2026-11-07) | Bridge swaps call `document.startViewTransition()` when available; unsupported browsers fall back to immediate swap | Progressive enhancement; no polyfill required |
| 125 | `bridge-stream` transport (2026-11-07) | Server-sent Events (`EventSource`) with a small salt action to connect and register selectors; pushed fragments trigger `insular:render` | Lighter than WebSockets for one-way server-to-client updates |
| 126 | CLI diagnostic snippets (2026-11-07) | Errors print the offending source lines, line numbers, and a caret under the reported column | Faster debugging without opening files manually |
| 127 | `mrk-*` ownership (2026-11-08) | `mrk-ir` and `mrk-components` are owned by us and currently unused elsewhere; we can change them to fit insular's needs as their first use case | Eliminates external-dependency risk and lets us co-design the format/AST with insular v0.2+ |
| 128 | `mrk-css` ownership (2026-11-08) | `mrk-css` is also owned by us and unused elsewhere; it is available for future build-time CSS processing, design-token generation, or v0.2 typed component styles | Keeps the option open without adding it to v0.1 |
| 129 | CSS `url()` rewriting (2026-11-08) | `url(...)` references inside component CSS siblings and theme CSS files are rewritten during build to content-hashed output URLs using a structure-preserving string scanner; absolute, data, and fragment URLs are left unchanged; component assets (images, fonts, SVGs) are indexed in `AssetManifest` | Completes the asset-hashing promise from decision 117; preserves CSS whitespace and avoids a full CSS AST round-trip |
| 130 | Component CSS scoping (2026-11-08) | Opt-in local scoping via `<name>.config.json` `{ "css": { "scope": "local" } }`; adds `data-insular-component="<tag>"` to every component root and a hashed `insular-component-scope-<hash>` class when local; selectors in the component CSS are prefixed with `.insular-component-scope-<hash>` during build; nested rules inherit scope through CSS nesting; `@keyframes`/`@font-face`/`@page`/`@import`/`@charset`/`@namespace` and `@scope` are left untouched | Keeps component styles encapsulated without changing the authoring model; the `data-insular-component` attribute gives a stable, inspectable hook for devtools and theme overrides |
| 131 | Plan directory (2026-11-08) | Detailed specifications move from `PLAN.md` to `plan/*.md`; `PLAN.md` remains the contract/index with milestones, decisions, risks, conventions, and repository layout | `PLAN.md` had grown past 3000 lines; splitting keeps the contract readable while specs can expand |
| 132 | DESIGN.md token source (2026-11-08) | One `DESIGN.md` per project, auto-discovered at the site root or configured via `insular.json` `"design": { "system": "…" }`; YAML front matter generates `out/insular-tokens.css`; hand-written `css.tokens` remains a lightweight alternative | Reuses the Google Labs DESIGN.md format for agent-readable design systems; one file per project keeps the model simple |
| 133 | Typography tokens (2026-11-08) | `DESIGN.md` `typography` entries generate `--typography-<name>-font-family/size/weight/line-height/letter-spacing` CSS variables; omitted fields use documented defaults; `fontFamily` is quoted and appended with a system stack unless it already ends in a generic family | Gives full typography control through tokens while keeping component CSS explicit |
| 134 | No magic typography classes (2026-11-08) | No `.type-*` utility classes, no `font()` helper, no component-config typography shortcut, and no auto-styling of rendered Markdown headings | Keeps the system explicit and avoids magic; sites/themes own how tokens are applied |
| 135 | Gallery does not render DESIGN.md prose (2026-11-08) | The gallery renders component previews only; DESIGN.md prose is the author's responsibility | Prose belongs to the design-system documentation surface, not the component test bed |
| 136 | OKLCH color conversion tool (2026-11-08) | `insular convert colors --to oklch [--write] <paths…>` converts hex colors in CSS files and DESIGN.md YAML front matter to `oklch()`; CSS files keep the original hex in `/* hex: #… */`; DESIGN.md keeps it in a YAML inline comment `# hex: #…`; `mrk-css` provides the color math | Automates a frequent manual task and keeps source files readable with both forms |
| 137 | Email CLI behind feature flag (2026-11-09) | `insular email` subcommand is gated behind an `email` Cargo feature in `insular-cli`; `insular-email` is an optional dependency; the command is omitted from the binary when the feature is disabled | Keeps the default CLI binary small for users who only need static sites; email users opt in at compile time |
| 138 | Email built-in component loading (2026-11-09) | Built-in `email-*` components are written to a temporary directory and auto-imported for every loaded email template; the `default()` expression function is available in email templates for fallback values; inline `??` coalesce is also supported | Lets users use built-ins without explicit imports while keeping the analyzer's explicit-import invariant intact; `default()` gives readable fallback syntax for email props |
| 139 | SVG authoring support (2026-11-10) | SVG can be authored and composed via components; `<svg>` descendants keep original case (`clipPath`, `linearGradient`, etc.); common SVG void elements auto-close inside `<svg>`; `mrk` renders SVG void elements without a closing tag | Required by `peninsular` view layer; implemented in `mrk-html` parser, `mrk` renderer, and `insular-core` analyzer/renderer |
| 140 | SVG limitations (2026-11-10) | Case preservation and void-element handling are depth-based inside `<svg>`; `<foreignObject>` does not switch back to an HTML context, and elements that may contain children (`linearGradient`, `feMerge`, `animateMotion`, etc.) must be closed explicitly | Keeps the parser change small and bounded; full HTML5 foreign-object context switching is deferred |
| 141 | Git-backed component sources (2026-12-03) | `insular component add`/`clone`/`update`/`downgrade` accept SSH and HTTPS git URLs; shell out to the user's `git` CLI so auth/SSH agent just work; clone into a temp dir and copy into `components/<name>/` | Supports private component libraries without adding a Rust git dependency or managing credentials |
| 142 | Git ref and path selection (2026-12-03) | `--tag`, `--branch`, `--rev` select the git ref; no flag uses the remote default branch; `--path` selects a component inside the repo | Matches git conventions and supports monorepo component libraries |
| 143 | Git source canonical form (2026-12-03) | Lockfile source is `git+<url>?path=<path>&ref=<ref>#<sha>`; an optional `revision` field also stores the resolved SHA | Source string is human-readable and self-contained; `revision` gives programmatic access for update checks |
| 144 | M24 gallery styles seam (2026-12-18) | `crates/insular-cli/src/gallery/styles.rs` remains a 287-line constants-only module; other implementation modules are ≤200 lines | Embedded CSS/JS strings read best as one constant block; splitting them adds no navigational value |
| 145 | Component hash unification (2026-12-19) | `component add` and `component package` both compute the component hash as a single `sha256:` hex digest over sorted `name:file_sha256\n` entries; `add` previously double-hashed the digest (SHA-256 of the raw digest bytes) while `package` single-hashed it | `add` could not verify components produced by `package`; unification is a behavior change inside insular-0038, not purely structural. Compatibility impact (GEN-05): `insular.lock.json` hashes written by CLI ≤0.4.3 are double-hashed and fail re-verification under manifest version 1 with a hash mismatch error; they must be re-added or re-packaged, and manifest version 1 has no format marker for silent fallback |
| 146 | Restored email path methods (2026-12-19) | `insular-0067` restored `BuiltinDir::path` and `EmailTemplate::builtins_path` after review; no public API was removed | Restores published API surface and covers it with a `builtins_path` test |
| 147 | Local gate only until CI is runnable (2026-12-19) | `scripts/check.sh` is the single gate; no CI config is claimed or shipped while the remote is GitLab and the workspace depends on unpublished sibling path crates (`../mrk-*`, `../tokens-color`) | A GitHub workflow would never run on GitLab and could not build a clean checkout; docs must state the current truth (GEN-08) until the sibling crates are published and a runnable pipeline exists |
| 148 | mrk 0.11.1 / mrk-css 0.2.0 / tokens-color 0.1.5 migration (2026-12-21) | Workspace depends on published `mrk 0.11.1`, `mrk-css 0.2.0`, and `tokens-color 0.1.5`; local `mrk`/`mrk-css` paths and patches removed; `mrk-parse-html` (renamed from `mrk-html`) and `mrk-components` path siblings updated to registry `mrk 0.11.1`. `mrk 0.11` renders SVG elements with closing tags, replacing the old auto-close behavior recorded in decision 139; `mrk-css 0.2.0` still depends on `mrk ^0.10`, so the lock contains both `mrk 0.10.0` and `0.11.1` | Upstream published releases and API changes required migrating `TagName`/`AttributeName`/`AttributeValue`/`AttributeType::KeyValue`; closing SVG tags are valid XML/HTML and match `mrk 0.11`; the duplicate `mrk` version is isolated to `mrk-css` until it updates its dependency |
| 149 | Parser crate rename to mrk-parse-html (2026-12-21) | Sibling package `mrk-html` renamed to `mrk-parse-html`; insular depends on `mrk-parse-html = "0.1.0"` and migrated to its `AttributeValue` enum, `Span::start()`/`Position`, and `ParseErrors` API | Upstream rename and span/attribute API changes; package directory remains `../mrk-html` |
| 150 | mrk-parse-html and mrk-style 0.1.0 published (2026-12-21) | `mrk-parse-html` 0.1.0 and `mrk-style` 0.1.0 are published on crates.io; insular resolves `mrk-parse-html = "0.1.0"` from crates.io (path removed); `mrk-components` remains the only local patched sibling; insular has no direct dependency on `mrk-style` | Use published parser crate; keep `mrk-components` local until a compatible release exists; record `mrk-style` availability for future style-resolution work |
| 151 | DESIGN.md generic parsing via design-md 0.2.0 (2026-12-21) | `site::design` uses `design_md::parse_generic`, `GenericDoc::flatten`, `resolve_references`, `front_matter_range`, and `format_font_family`; local serde_yaml DESIGN.md flattening is removed; `serde_yaml` remains for Markdown frontmatter | design-md 0.2.0 owns the generic Google Labs DESIGN.md grammar and CSS token flattening, giving consumers one shared implementation |
| 152 | mrk-components 0.1.0 published (2026-12-21) | Workspace resolves `mrk-components = "0.1.0"` from crates.io; the last `[patch.crates-io]` entry was removed; all external dependencies are registry versions | mrk-components 0.1.0 supports mrk 0.11.1; local path co-development is no longer needed |
| 153 | JS assets inside the insular crate (2026-12-21) | `js/runtime` and `js/salt` (TypeScript sources, tests, and checked-in `dist`) moved to `crates/insular/js/`; `build.rs`, `include_str!` paths, fixture tests, `scripts/check.sh`, `.gitignore`, and docs updated; `cargo package --list -p insular` includes all 105 JS files | The `insular` `.crate` must be self-contained and buildable without the repository checkout; keeping the JS packages under the crate makes `cargo publish` verification work |
| 154 | mrk-css 0.2.1 (2026-12-21) | Workspace resolves `mrk-css = "0.2.1"` from crates.io; `mrk-css` now depends on `mrk ^0.11`, so the lock deduplicates to a single `mrk 0.11.1` and removes `mrk 0.10.0` | Upstream release aligns `mrk-css` with `mrk 0.11`; eliminates the duplicate `mrk` version recorded in decision 148 |
| 155 | Release metadata and publish cycle fix (2026-12-21) | Publishable crates (`insular`, `insular-core`, `insular-macros`) include crate-local `README.md` and `LICENSE-MIT`, explicit `readme`/`documentation` metadata, and GitHub repository/homepage URLs; workspace MSRV documented as 1.99.1 (supersedes decision 24's 1.88); `insular-macros` no longer dev-depends on `insular` (entry integration test moved to `crates/insular/tests/macros_entry.rs`), breaking the publish cycle; repo-only `tests/gallery_parity` and `tests/site.rs` excluded from the `insular` package | crates.io requires publishable crates to be self-contained with metadata, and `insular-macros` must be publishable before `insular` |
| 156 | Dependency duplication review for alpha (2026-12-21) | Reviewed the six remaining splits (`bitflags`, `hashbrown`, `miniz_oxide`, `syn`, `tower`, `webpki-roots`); no safe in-semver collapse is available (`oxc_*` pinned, `tower-lsp`/`lsp-types`, `serde_yaml`/`design-md`, upstream proc-macro `syn` versions); `ureq` 2→3 migration deferred to a post-alpha card | Avoid destabilizing the alpha release with major dependency migrations; duplicates are documented with concrete blockers in `crates/insular-cli/docs/checks.md` |
| 157 | GitHub Actions CI (2026-12-21) | Added `.github/workflows/ci.yml` running `./scripts/check.sh` on push to `main`, pull requests, and manual dispatch with Rust 1.99.1, Node.js 24, Cargo tools, npm ci, and Playwright browsers; GitHub (`origin`, `git@github.com:signaes/insular.git`) is now the primary remote, superseding decision 147 | All sibling dependencies are published and a runnable GitHub host exists, so RUST-09 CI half is now satisfied |
| 158 | First public alpha version (2026-12-21) | Workspace version `0.6.0-alpha.1` across all crates and internal dependency requirements; release tag `v0.6.0-alpha.1` | First public crates.io release is a pre-release alpha; 0.6.0 signals the next minor line while remaining semver pre-1.0 |
| 159 | Publish CLI, email, and LSP crates (2026-12-21) | Removed `publish = false` from `insular-cli`, `insular-email`, and `insular-lsp`; added per-crate README/LICENSE, readme/documentation metadata, keywords/categories; published all three at `0.6.0-alpha.1` to reserve crates.io names | Reserves the crate names and makes CLI/email/LSP installable from crates.io; supersedes decision 47's exclusion of `insular-cli` |
| 160 | CLI docs embedded inside insular-cli crate (2026-12-21) | Moved repository `docs/` to `crates/insular-cli/docs/`; CLI `include_str!` paths and README/PLAN links updated; `cargo package --list -p insular-cli` includes all docs | `insular docs`/`insular man` embed docs at compile time, so the published CLI package must contain them; mirrors decision 153 for JS assets |
| 161 | Alpha tag provenance for CLI/email/LSP (2026-12-21) | Tag `v0.6.0-alpha.1` remains at `96b8153` (immutable); `insular-email`/`insular-lsp`/`insular-cli` `0.6.0-alpha.1` were published from later commits `104d747`/`9bc5fbe` after removing `publish = false` and moving CLI docs into the crate | Existing tags are append-only; next release/tag should include all six crates in one commit so tag and published artifacts align |
| 162 | 0.6.0-alpha.2 documentation release (2026-12-23) | Scrubbed private GitLab/Forgejo hostnames, group and user names, private mail domain, and local home paths from tracked docs and cards; bumped all six crates and the release tag to `0.6.0-alpha.2` with no code changes | Published artifacts and docs must match the cleaned public repository; existing tags stay immutable (decision 161), and the earlier releases keep their old metadata |
| 163 | Components in markdown content (2026-12-25) | Markdown bodies under `content/` use the same raw HTML syntax as HTML pages: `<link rel="insular-import">` lines and component tags are passed through by pulldown-cmark, analyzed as a page fragment, and expanded in both `site/pipeline/render/markdown_page.rs` and `view_engine/content.rs`; diagnostics are mapped back to markdown file:line through an event source map, and a missing import is reported as `unknown component`. Compatibility note: markdown body text and component props are now interpolated and strict prop-checked like HTML pages, while code spans and blocks (`<pre>`, `<code>`, fenced, indented, and inline code) stay literal and are not analyzed; `ViewEngine::render_content` expands components but does not run `prop_check`, matching `ViewEngine` HTML pages | Reuses the HTML authoring rules, imports, slots, directives, islands, salt, and asset scan without introducing a second fence syntax; preserves invariant 4 (unimported tags stay literal HTML), invariant 1 (code samples are not interpolated), and the existing markdown doctype/malformed-HTML error behavior |
| 164 | `site` Cargo feature gate (2026-12-24) | `insular` default features are `macros` and `site`; `site` gates the static-site pipeline (`Site`, `BuildOptions`, `site` and `ts_compile` modules, `pulldown-cmark`, `serde_yaml`, `image`, `ravif`, `oxc_*`), while `ViewEngine`, `Template`, and the `mrk` re-exports build with `default-features = false`; `insular-lsp` depends on `insular` with `default-features = false, features = ["site"]` | Backends that only render components or pages through `ViewEngine` do not pay for the site pipeline; the feature stays on by default for the CLI and normal library use |
| 165 | `{{ components('…') }}` import helper (2026-12-25) | `<link rel="insular-import" href="{{ components('card/card.html') }}">` resolves against the site's `components/` directory (or an alias name) at analysis time, in pages, layouts, components, markdown content, `insular check`, `ViewEngine`, and the LSP; relative hrefs and bare aliases keep working; `Aliases` carries the `components` root from the config loader | Removes depth-dependent relative import paths; the helper is the documented default form |
| 166 | Trivia in named-slot-only components (2026-12-25) | `has_unmatched_default_slot` ignores whitespace-only text and comments, so a component that declares only named slots accepts a raw HTML block with `<template slot="…">` children on their own lines; anything else in the default slot still reports the `has no default <slot>` error | Matches the renderer, which already treats whitespace-only caller content as empty; markdown raw HTML blocks always wrap named templates in newlines |
| 167 | Markdown content files in `insular-lsp` (2026-12-26) | `insular::site::markdown::analyze(source, path, aliases)` exposes the build's markdown body analysis; `insular-lsp` picks the analyzer by file type and analyzes `*.md` content for diagnostics (at markdown lines), go-to-definition, and prop completion | The editor matches `insular check` for markdown content pages instead of parsing them as HTML |
| 168 | 0.6.0-alpha.3 release (2026-12-26) | Bumped all six crates and internal dependency requirements to `0.6.0-alpha.3` at commit `10bf194`; tag `v0.6.0-alpha.3` annotated on that commit and pushed to GitHub and GitLab; published `insular-core`, `insular-macros`, `insular`, `insular-email`, `insular-lsp`, and `insular-cli` `0.6.0-alpha.3` to crates.io in that order after a GLM-5.3-Flash release review (PASS) and a green GitHub CI run on the pre-bump tree; release includes the `site` feature gate, components in markdown content, the `components()` import helper, the slot trivia fix, markdown LSP support, and the documentation updates | First alpha with components in markdown pages and markdown LSP support; published from the same commit as the tag (decision 161) |
| 169 | Hooks and CI run the gate at release time (2026-12-26) | Tracked Git hooks in `.githooks/` installed with `scripts/install-hooks.sh` (`core.hooksPath`): `pre-commit` runs only the Rust unit tests (`cargo test --workspace --lib --bins`), `pre-push` runs `scripts/check.sh` only when a `refs/tags/v*` tag is pushed; `.github/workflows/ci.yml` runs the gate on tag pushes (`v*`) and manual dispatch instead of pushes to `main` and pull requests | The full gate takes minutes; running it on every commit and push slowed release work, while the tag push and manual dispatch still run the complete gate before anything is published (supersedes the trigger list of decision 157) |
| 170 | `insular dev --no-serve` (2026-12-28) | `insular dev` takes `--no-serve`: run the initial build and the watch loop without binding `--port` or starting the HTTP server, for frameworks that serve their own app and consume `dist/`; the watcher also covers `DESIGN.md` | Frameworks such as Peninsular render Insular views at runtime and serve their own HTTP app, so they need only the build-and-watch half; the flag name is fixed because they spawn it directly |
| 171 | Dev watch loop as library API (2026-12-28) | `insular::dev::{watch, DevWatch, DevOptions, BuildEvent, BuildFailure, should_rebuild}` lives in `insular` behind the `watch` feature (included by `site` and default features); `notify` and `tokio` are optional dependencies under `watch`; watched paths, ignore rules (`dist`/output dir and editor swap files), and debounce timing live only in `insular`; `insular dev` and `--no-serve` wrap the API and keep HTTP/SSE/printing in the CLI | Frameworks embed the build-and-watch loop in-process instead of spawning the CLI and polling `dist/assets.json`; one owner for watch rules, with cancellation through `DevWatch::shutdown` or drop |
| 172 | Render metadata and salt bundle API without `site` (2026-12-28) | `insular::view_engine::{metadata_from_nodes, metadata_from_html}` and `insular::salt_assets::{collect_usage, collect_usage_from_nodes, bundle_name, generate_bundle, inject_salt_script, inject_salt_script_nodes, SaltUsage}` are public without the `site` feature and call the same scanners/generator/injector as `ViewEngine` and the static build; `RenderMetadata::merge` unions every field including `bridge_links` and `bridge_stream`; `generate_bundle` returns an empty string for an empty usage and `inject_salt_script_nodes` leaves the tree unchanged (no tag); `inject_salt_script_nodes` appends the module script at the end of the first `<body>` (or top-level nodes without a body) | Hosts rendering templates themselves through `insular_core` can ship the identical `salt-<hash>.js` bundle the static build writes without pulling in the `site` pipeline; one implementation avoids a second attribute scanner |
| 173 | Salt exclusive toggle (2026-12-28) | New built-in action `toggle-exclusive(group, target, className)`: `group` is a selector or selector list of group members, `target` resolves the trigger's own item through the existing target/scope rules, and `className` marks the open member; opening a closed item closes every other member, clicking the open item closes it, and at most one member stays open; static arguments only; worst-case salt size budget raised from 26 KiB raw / 12 KiB gzipped to 28 KiB raw / 13 KiB gzipped | Expresses single-open groups (accordions, exclusive cards, menus) in markup without chaining actions or a custom script; budget bump covers the new module (`toggle-exclusive.js`) |
| 174 | Salt attribute action (2026-12-28) | New built-in action `set-attr(target, name, value, off?)`: with three arguments it sets `name` to `value` on every resolved target; with a fourth argument it toggles the pair, writing `off` when the current value equals `value` and `value` otherwise, and removing the attribute when `off` is the empty string; `target` follows selector, selector-list, `self`/`document`, and `scope(...)` rules; `name`, `value` and `off` are static strings; invalid names/values log an error and are a no-op; worst-case salt size budget raised from 28 KiB raw / 13 KiB gzipped to 29 KiB raw / 14 KiB gzipped | Keeps attributes such as `aria-expanded` in sync from markup without a custom script, and allows removing an attribute from a binding without adding a second action; budget bump covers the new module (`set-attr.js`) |
| 175 | Salt URL action (2026-12-28) | New built-in action `set-url`: `set-url(url, mode)` writes a static literal URL and `set-url(target, attr, mode)` reads `attr` from the first resolved target with a non-empty value; `mode` is `replace` (`history.replaceState`) or `push` (`history.pushState`), state is preserved, `target` follows selector, selector-list, `self`/`document`, and `scope(...)` rules; static arguments only; invalid mode or non-string URL/attribute name logs an error and is a no-op, and missing targets, missing/empty attributes, empty URLs, or missing `history` are no-ops; worst-case salt size budget raised from 29 KiB raw / 14 KiB gzipped to 31 KiB raw / 15 KiB gzipped | Reflects state such as `?product=slug` or the selected tab in the browser URL from markup without a custom script, and avoids interpolation by reading per-row URLs from the triggering element at event time |
| 176 | Bridge link history (2026-12-28) | `:bridge` config accepts `history` as `push`, `replace`, or `none`; links default to `push`, forms to `none`; the URL updates only after a successful swap, failed requests leave it untouched, and `popstate` re-requests the current URL with `X-Insular-Bridge: 1` and swaps the `target`/`swap` recorded in `history.state` without pushing again; missing targets are no-ops; the analyzer rejects invalid history values; history code ships only in bundles with bridge links; worst-case salt size budget raised from 31 KiB raw / 15 KiB gzipped to 34 KiB raw / 16 KiB gzipped | Bridged navigation can address shareable/reloadable state and support back/forward without custom scripts; budget bump covers the history handling in `bridge-links.js` |
| 177 | `.svg` files as components (2026-12-29) | Imports accept `.svg` in addition to `.html` (helper, alias, relative, and `as=` forms); any other extension remains an unknown-component error. An `.svg` component is analyzed by the same analyzer, must parse with exactly one `<svg>` root element (leading XML prolog, DOCTYPE/comment header, BOM, and `xmlns` accepted), keeps SVG name casing and paired empty-element tags, and renders its root inline with forwarded attributes and the `data-insular-component` stamp. Runtime discovery lists flat `<name>.svg` files and nested plain subdirectories; when both `<name>.html` and `<name>.svg` exist, `.html` wins with a stderr warning (same pattern as `.ts` over `.js`). Versioned manifests remain `.html`-only | Lets design-tool SVG exports be imported and composed directly as components without copying raw markup or wrapping them in `.html` shells; reuses the template analyzer and renderer instead of a second SVG pipeline |
| 179 | 0.6.0-alpha.5 release (2026-12-30) | Bumped all six crates and internal dependency requirements to `0.6.0-alpha.5` at commit `124b863`; tag `v0.6.0-alpha.5` annotated on that commit and pushed to GitHub and GitLab; published `insular-core`, `insular-macros`, `insular`, `insular-lsp`, `insular-email`, and `insular-cli` `0.6.0-alpha.5` to crates.io in that order after a GLM-5.3-Flash release review (blocking TSX map callback, component name and manifest path defects fixed before publishing); release includes TSX component authoring over the existing render path, JSON data imports, and runtime focus/listener/escaping hardening | Third alpha with the declarative TSX component authoring model; published from the same commit as the tag (decision 161) |
| 180 | 0.6.0-alpha.6 release (2026-12-30) | Bumped all six crates and internal dependency requirements to `0.6.0-alpha.6` at commit `d9170f8`; tag `v0.6.0-alpha.6` annotated on that commit and pushed to GitHub and GitLab; published `insular-core`, `insular-macros`, `insular`, `insular-lsp`, `insular-email`, and `insular-cli` `0.6.0-alpha.6` to crates.io in that order after a GLM-5.3-Flash release review (PASS, no blocking findings); release includes stateful TSX initial-state rendering in site builds and runtime view aliases, `Aliases::with_precompiled_state` and `TsxValue::to_template_value` | Maintenance alpha for the stateful TSX server-render seam required by runtime islands; published from the same commit as the tag (decision 161) |
| 181 | 0.6.0-alpha.7 release (2026-12-30) | Bumped all six crates and internal dependency requirements to `0.6.0-alpha.7` at commit `051c1f9` with the TSX import-tag fix at `88e9342` (the tagged commit); tag `v0.6.0-alpha.7` annotated on `88e9342` and pushed to GitHub and GitLab; published `insular-core`, `insular-macros`, `insular`, `insular-lsp`, `insular-email`, and `insular-cli` `0.6.0-alpha.7` to crates.io in that order after a GLM-5.3-Flash release review (initial FAIL found TSX child import tag mismatch when manifest name differs from file stem; fixed with `as=` import aliases and analyzer-side regression test; second review PASS); release includes fragment lowering, imported child components, template literals and `.tsx` sibling asset stems | First alpha with composable TSX templates; published from the tagged fix commit (decision 161) |
| 182 | 0.6.0-alpha.8 release (2026-12-30) | Bumped all six crates and internal dependency requirements to `0.6.0-alpha.8` at commit `a54cdbf` with the coverage-fallback test fix at `4e1c490` (the tagged commit); tag `v0.6.0-alpha.8` annotated on `4e1c490` and pushed to GitHub and GitLab; published `insular-core`, `insular-macros`, `insular`, `insular-lsp`, `insular-email`, and `insular-cli` `0.6.0-alpha.8` to crates.io in that order after a GLM-5.3-Flash review (PASS, three non-blocking notes); `./scripts/check.sh` exit 0 with 100% lines and functions; release includes TSX `island="name"` lowering to `:island`, component-root island hydration in place, keydown transition forwarding, TSX island default-export stripping and salt bundle filtering of non-salt transition actions | First alpha that can mount a TSX component island from a TSX template; published from the tagged commit (decision 161) |
| 183 | TSX authoring types (2026-12-30) | `insular check` and non-dry-run `insular build` emit `.insular/runtime.d.ts` and `.insular/components.d.ts` in the site root and create a `tsconfig.json` mapping `@insular/runtime` to those declarations when absent (an existing tsconfig is preserved); TSX components import `defineComponent` and `state` from `@insular/runtime`, and the browser resolves the same specifier through the page import map | Editor-visible types for TSX component authoring without npm packages or magic globals; declarations stay generated and deterministic |
| 184 | 0.6.0-alpha.9 release (2026-12-30) | Bumped workspace and internal dependency requirements to `0.6.0-alpha.9` at `85e0ade`, added TSX authoring types at `b365ee6` and `a7d2797`, and ignored example generated files at `20ca4e7` (tagged commit); tag `v0.6.0-alpha.9` annotated on `20ca4e7` and pushed to GitHub and GitLab; published `insular-core`, `insular-macros`, `insular`, `insular-lsp`, `insular-email`, and `insular-cli` `0.6.0-alpha.9` to crates.io in that order after GLM-5.3-Flash review PASS with non-blocking notes (dry-run/wrong-path type writes fixed in `a7d2797`); `./scripts/check.sh` exit 0 with 100% lines and functions; release includes island-union emission (`insular-0165`) and generated `@insular/runtime` authoring types with tsconfig path mapping (`insular-0166`) | Alpha with editor-visible TSX types; published from the tagged commit (decision 161) |
| 185 | TSX component distribution and versioned rendering (2026-12-30) | `component package` copies `<name>.tsx` into `dist/v<version>/` with hashes, `component clone` fetches and renames root `<name>.tsx`, and `component add` installs TSX manifests from URLs or git; manifest-backed versioned imports and `:version` resolve root or `dist/v<version>/` `.tsx` through precompiled templates and state; site build artifacts exclude versioned TSX copies from standalone `tsx/` outputs; README and component/distribution guides document TSX authoring, types, and distribution | Makes TSX components first-class in the versioned component distribution path and gives each TSX component explicit editor-visible runtime imports |
| 186 | 0.6.0-alpha.10 release (2026-12-30) | Bumped workspace and internal dependency requirements to `0.6.0-alpha.10` at `d18b3f9` with documentation/board commits `f2795fe`/`580e481` (tagged commit); tag `v0.6.0-alpha.10` annotated on `580e481` and pushed to GitHub and GitLab; published `insular-core`, `insular-macros`, `insular`, `insular-lsp`, `insular-email`, and `insular-cli` `0.6.0-alpha.10` to crates.io in that order after GLM-5.3-Flash review PASS (one process note about committing untracked files resolved before tag); `./scripts/check.sh` exit 0 with 100% lines and functions; release includes TSX packaging/cloning and versioned TSX rendering (`insular-0167`) | Alpha with TSX component distribution and versioned rendering; published from the tagged commit (decision 161) |
| 187 | TSX island state seeding (2026-12-31) | Island props carry the effective server state under the reserved `state` entry in `data-insular-props` (an explicit invocation `state` prop wins over `state.initial`); generated TSX island `init`, `mountTsxComponent`, and `autoMountTsxIslands` seed model state from `props.state` with a `state.initial` fallback and strip the reserved key from user props; `autoMountTsxIslands` reads `data-insular-props` then `data-props` | Server-rendered explicit state must hydrate with the same panels and markup the server produced; the existing serialized `state` entry keeps HTML unchanged for default state and avoids a second attribute, while `state` is documented as reserved for stateful components |
| 188 | TSX fragments and null VNode props (2026-12-31) | TSX lowering emits classic fragment calls `h(h.fragment, null, …)` through an `h.fragment` sentinel; `h()` treats `null`/`undefined` props as `{}`; the runtime VNode gains a `fragment` kind with create/patch/destroy, keyed children inside fragments, component-root fragment hydration/empty-root fill/patching, and fragment-aware hydration markup comparison; server template output is unchanged; TSX islands with a multi-root fragment render skip the redundant template `view.js` emission while HTML island templates still reject multiple roots per §9.10; authoring types declare `fragment` and map `jsxFragmentFactory` to `h.fragment`; the browser runtime raw size budget is raised from 41 KiB (41984 B) to 42 KiB (43008 B) for this card alone, then to 44 KiB (45056 B) once combined with insular-0175's class normalization (44752 B raw observed after both merges) | Fixes TSX fragment components and islands crashing in the browser while matching existing server template fragment semantics; fragment support adds about 1 KiB raw to the runtime bundle (42464 B raw observed), following the runtime budget bumps recorded for earlier island features |
| 189 | TSX binding expression parity (2026-12-31) | Template expressions add ternary `?:`, array `[...]`, and object `{...}` literals (object keys identifier/string/number, sorted deterministic map order, duplicate keeps last); `lower_template` lowers them in attributes, render-local consts, template literals and text children (`&&` text children included), and rejects `style={{…}}` objects with a `file:line:col` diagnostic; `class` values normalize arrays/maps on the server renderer and in `vdom.normalizeClass` (Vue rules: strings kept, falsy dropped, nested arrays flattened, map keeps truthy keys in sorted order), while other attributes keep compact JSON; client generated views emit `conditional(...)` and `normalizeClass(...)`, runtime raw size budget raised 41 KiB to 44 KiB once combined with insular-0172 (`44752` B raw, `14391` B gzip observed after both merges) | Keeps the Rust template evaluator and TSX client render in lockstep for declarative bindings without adding dependencies or a JS engine; rejects `style="[object Object]"`; records the truthiness caveat (server treats empty list/map falsy, native JS TSX conditions treat them truthy) so examples restrict conditions to scalars; budget bump covers `conditional` and `normalizeClass` per research |
| 190 | TSX transition effects and one island event executor (2026-12-31) | `TransitionResult<State>` accepts `{ state, effects? }` and `{ bridge, effects? }` alongside plain `State` (wrappers recognized by own `state`/`bridge` keys, so those keys stay reserved on plain state objects); new `effects.ts` defines the `Effect` union (`focus`/select, `scrollIntoView`, `after`, `animationend`, `request`, `history`, `storage`, `emit`) and constructors (`focusOn`, `scrollIntoView`, `after`, `animationEnd`, `request`/`submitForm`, `historyPush`, `historyReplace`, `storageSet`, `storageRemove`, `emitEvent`), mirrored in `.insular/runtime.d.ts`; `island.ts` extends `IslandEvent`/`runIslandEvent` with those effects (timers and animationend listeners cleaned on unmount or superseding transition; `after`/`animationend`/`scrollIntoView` honor reduced motion at the effect edge; `request` reuses `submitBridge` with form encoding, GET query strings and history); generated TSX island modules map results through `transitionOutcome`/`transitionEvent`, and `mountTsxComponent` runs the same executor so both mount paths behave identically; effects run after render; browser runtime raw/gzip budgets raised from 44 KiB/16 KiB to 60 KiB (61440 B)/20 KiB (20480 B) for this card alone, then to 62 KiB (63488 B)/20 KiB once combined with insular-0176's component VNodes (62530 B raw / 18927 B gzip observed after both merges) | Gives TSX transitions declarative focus, timers, animation completion, bridge requests, history, storage and events without imperative DOM writes, and removes the second effect-less mount path; the stale-follow-up pattern stays a reducer phase guard (`closed` acts only from `closing`), documented in the components guide; the budget bump covers `effects.js`, the shared executor and outcome/effect mapping |
| 191 | TSX island component VNodes and client child modules (2026-12-31) | `h(Descriptor, props, children)` creates a component VNode; `diffpatch` mounts a child instance, patches props in place, keys and destroys nested components, applies server-compatible `data-insular-component`/forwarded `class`/`style`/`data-*`/`aria-*` root rules, and adopts server markup lazily on hydration; `tsx/<name>.js` and `islands/<name>.js` rewrite relative TSX/HTML child imports to emitted `tsx/` modules, HTML/SVG children compile to client descriptor modules, `mountAll`/`autoMountTsxIslands` skip nested roots, and TSX island template view codegen failures are skipped because TSX islands render lowered JS; browser runtime raw size budget raised from 44 KiB (45056 B) to 52 KiB (53248 B) for this card alone, then to 62 KiB (63488 B) once combined with insular-0174's effects runtime (62530 B raw / 18927 B gzip observed after both merges; gzip budget 20 KiB) | Islands can compose imported TSX and HTML/SVG child components with props, keys, events, and hydration instead of only rendering literal tags; component VNode mount/patch/destroy and import resolution add about 6 KiB raw to the runtime bundle |
| 192 | TSX lifecycle hooks, delegated events and cross-island channels (2026-12-31) | `defineComponent` accepts optional `lifecycle` (`mount`/`updated`/`unmount`, receiving `{ props, state, root, dispatch }` and `previousState` on `updated`, with cleanup returned from `mount`/`updated`) and `events` (`event: action` or `{ action, selector? }` delegated on the island root in capture phase with custom-event `detail` passed as `arg`); `lifecycleHook`/`componentEventListeners`/`bindComponentEvents` in `component.ts` serve both `mountTsxComponent` and generated island modules (optional `mounted`/`updated`/`unmounted` on `IslandModule`); manifest extraction records only static declarations, `manifest_json` appends `lifecycle`/`events` only when non-empty, and `island_module_with_features` wires only declared hooks/events so default generated output stays byte-identical; new module-scoped `channel.ts` (`subscribe`/`publish`) plus `broadcast` effect and `IslandEvent` make cross-island coordination explicit without document globals; templates and SSR output are unchanged (hooks are browser-only after render/hydration), generated `@insular/runtime` declarations cover the new types/constructors, and runtime raw budget rises from 60 KiB to 64 KiB (65536 B) for this card alone, then to 70 KiB (71680 B)/21 KiB (21504 B) once combined with insular-0176's component VNodes (69434 B raw / 20738 B gzip observed after all merges) | Exposes lifecycle work, drag/focus/scroll/custom DOM events and inter-island selection commands declaratively in TSX islands without top-level DOM side effects or separate scripts; malformed lifecycle/events declarations are manifest errors or ignored at runtime, listener cleanup and hook cleanup ordering are shared across both mount paths, and the budget bump covers `channel.js`, lifecycle/event helpers and hook execution in the runtime bundle |
| 193 | Declarative motion components (2026-12-31) | One generic built-in `<motion as="tag">` component (default `div`) exposed to HTML by the explicit built-in import `href="insular:motion"` and to TSX by `import { Motion } from "@insular/runtime"`; props `as`, `initial`, `animate`, `exit`, `variants`, `transition` (`tween`/`spring`, `duration`, `easing`, `delay`, `stagger`, spring `stiffness`/`damping`/`mass`), `whileHover`, `whileTap`, `whileFocus`; SSR emits deterministic `data-insular-motion` canonical JSON plus initial inline transform/opacity style and shares the element builder between the interpreter and `components!` macro builders; the client `vdom` builder produces byte-identical attrs for hydration; runtime is a standalone tree-shaken `motion-<hash>.js` bundle per page (`style`/`state`/`driver` core + optional `spring`, `gesture`, `presence` modules; empty usage emits nothing), mounted on load and `insular:render` swaps; tween uses WAAPI when available with a JS fallback, springs use a small physics loop, gestures compose or interrupt animations, exit defers island DOM removal through the diffpatcher hook; reduced-motion/no-JS safety style block and final-state jump are injected only on motion pages; `RenderMetadata`/`ViewEngine`, TSX manifests (`usage.motion`), `insular test` HTML/JS snapshots, gallery previews and the parity fixture cover motion; drag/momentum, scroll-linked and layout/FLIP props report located "deferred motion slice" diagnostics and are tracked in §18; runtime bundle observed `61170` B raw/`18972` B gzip on this card alone, then `74576` B raw/`22196` B gzip once combined with the merged effects/VNode/lifecycle runtime and within the raised 73 KiB/22 KiB budget, motion modules budget 24 KiB raw/8 KiB gzip (`20958` B raw, `6811` B gzip observed; page bundles `15822` B tween-only and `20055` B all-features); no new dependencies | Settles the card's open surface and architecture decisions in `research/motion-components.md`: generic `as` component keeps HTML and TSX semantically identical, explicit built-in import preserves the explicit-import invariant, per-page feature bundles follow the salt pattern and keep non-motion pages free of motion JS, and WAAPI/JS fallback avoids a framework dependency |
| 194 | GLM-5.3-Flash review fixes for insular-0172 and insular-0174 (2026-12-31) | Multi-root TSX fragment islands stay wrapper-free: the server marks their sibling-root range with `<!--insular-island-->` / `<!--/insular-island-->` comments around the existing `data-insular-component`/`data-insular-island`/`data-insular-props` roots, and the client island runtime groups the range as one island (range patching, scoped selectors/listeners/effects) while single-root island output and non-island fragment siblings are unchanged (HTML island templates still reject multiple roots per §9.10), and the `request`/`submitForm` form effect reads live form control state (`value`, `checked`, `disabled`, `selectedOptions`, textarea `value`) and skips non-submitting input types instead of reading static attributes; tests cover the range marker markup, range island hydration/patching, and live form field reading in `island_effects_test.ts` | GLM-5.3-Flash read-only review found two blocking defects: multi-root fragment islands crashed/double-mounted in the browser and submitted forms sent stale/empty values; both fixed before re-review; the live form reader and wrapper-free range-island runtime add bytes, so the browser runtime budget is raised from 73 KiB/22 KiB to 84 KiB (86016 B)/25 KiB (25600 B) (`85677` B raw, `24651` B gzip observed; insular-0177 targets reducing it) |
| 195 | Runtime size minification and per-usage loading (2026-12-31) | `crates/insular/build.rs` now runs `oxc_minifier` 0.96 (`compress` + mangling, top-level mangling only for standalone runtime ESM modules; salt/motion concatenated bundles keep stable top-level names) and minified codegen with scoping, adding the `oxc_minifier` workspace/build dependency (PLAN §14); generated island views, TSX modules and island scripts have runtime named imports rewritten by `site/runtime_imports` to direct module files, the injected bootstrap imports `islands/island.js`, `runtime.js` and the `@insular/runtime` import map remain the full-barrel fallback, and `js_bundle::strip_module_borders` handles minified single-line ESM; motion exit marking moved from `diffpatch` to the motion `presence` bundle with a generic WeakSet exit hook; full runtime dropped from 74,576 B raw/22,196 B gzip to 32,013 B raw/13,146 B gzip on this card alone, then to 36,890 B raw/14,711 B gzip once combined with the merged range-island and live-form runtime fixes (budgets 37 KiB/15 KiB), motion modules from 20,958 B/6,811 B to 11,686 B/5,040 B (budget 24 KiB/8 KiB → 12 KiB/5 KiB), salt worst case from 34 KiB/16 KiB budget to 17,822 B/9,746 B observed (budget → 18 KiB/10 KiB); a new `scripts/usage-report.mjs` reports per-module/per-usage/motion footprints with caps (HTML island 7 modules 26,584 B/10,519 B, TSX island 10 modules 35,619 B/14,118 B, full runtime 36,890 B/14,711 B); research record in `research/runtime-size.md`; `motionVNode`/`Motion` stay in `vdom` because generated views and TSX islands call them synchronously while the standalone motion bundle is not importable; no behavior, hydration, focus, determinism, or public API regressions | Minification plus module-level import rewriting removes most shipped bytes and stops a small island page from loading the whole runtime graph; keeping the barrel/import map and rewriting only resolvable named imports preserves host-rendered pages, gallery previews and fallback imports |
| 196 | GLM review fixes for insular-0170 and insular-0173 (insular-0182) (2026-12-31) | `componentEventMessage` only passes `arg` for a genuine `CustomEvent` brand and never from native UIEvent `detail: 0`; `updated` hook cleanups use a stack in both `island.ts` and `component.ts` so re-entrant dispatch inside an `updated` hook cannot clobber nested cleanups; TSX manifest validation rejects salt-reserved event names (`click`, `input`, `change`, `keydown`, `submit`) with a `path:line:col` diagnostic and runtime event normalization ignores them; `autoMountTsxIslands` documents `data-insular-component="<name>"` root lookup, falls back to `data-props` only when `data-insular-props` is absent or empty, and logs malformed props and skips the root like `mountOne`; docs record the ES2022 `Object.hasOwn` browser baseline and updated per-usage runtime sizes; budgets unchanged (`tsx-island` 35,832 B raw/14,228 B gzip against 35 KiB/14 KiB, full runtime 37,103 B raw/14,821 B gzip against 37 KiB/15 KiB, HTML island 26,615 B raw/10,527 B gzip against 26 KiB/11 KiB); no new dependencies | Fixes the non-blocking GLM review notes from insular-0170 and insular-0173 and keeps the runtime under its existing budgets by reusing the salt event list and an inline custom-event brand check |
| 197 | Island asset graph (2026-12-31) | Site builds plan island modules from the union of island names rendered into pages (`data-insular-island`) and island definitions collected from analyzed page, layout, and component templates; `BuildReport.islands` reports that distinct count in real and dry-run builds, while pages still link only the islands they render; `islands::island_names_for_plan` names the union | Conditional or runtime-only island states still need their `out/islands/<name>.js` modules present for hydration after client-side updates or salt/bridge swaps; declaration-graph emission keeps `out/islands/` complete without changing per-page links |
| 198 | Range island marker hardening (2026-12-31) | Island components must have at least one element root: analysis reports a located diagnostic at the `:island` invocation when the component template (following delegated component roots) has only text, comments, or no roots, so root-free marker ranges are a build error instead of silently unmountable; `collectIslandRanges` filters roots by a non-null, non-empty `data-insular-island`, pairs markers per parent (stray or unmatched end markers are ignored; a newer start in the same parent supersedes an unclosed one; nested parents scan independently) instead of a global pop stack; `createRangeRoot` keeps range-wide queries and attribute reads while `setAttribute` targets the primary range root (first stamped island element, else first range element); `rangeContains` remains a simple sibling scan per event because island ranges span few siblings and an index would need patch invalidation; tests cover unstamped roots, stray/unbalanced/nested markers, text-only TSX island diagnostics, and range-root attributes; docs and plan/contract/authoring-format updated; no new dependencies | GLM re-review notes for insular-0172: absent `data-insular-island` made `null !== ""` true and discarded ranges whose first element was unstamped, stray ends in nested parents popped outer starts, text-only or empty island renders never mounted, and range-root attribute writes/reads were undocumented; marker scanning and the root-free island contract are now explicit and tested |
| 199 | TSX binding expression edge cases (2026-12-31) | `style` lowering rejects any expression whose lowered Insular AST may produce an object or array (object/array literals, ternary branches, `&&`/`||`/`??`, nested shapes, object-valued locals) with a located diagnostic; interpolation scanning in `template/analyze/text.rs` ignores braces inside quoted string literals (including escapes), so emitted `{{ … }}` keeps `{{`/`}}` text; client `vdom` serializes plain objects and arrays as compact JSON with recursively sorted keys for attributes and text (`stableJson`), element props canonicalize collections while component own props stay objects, and `diffpatch` writes serialized attribute values; generated JS view keys emit `["__proto__"]` computed own properties via `js_key`; `h` drops `false` children on both mount and patch while `text(false)` stays `"false"`, server `&&` text children lower to `condition ? right : null` so `{cond && false}`/`{cond && null}` and falsy string branches render empty on both sides; duplicate `dynamic_class` test removed; runtime observed 37,178 B raw/14,843 B gzip, usage caps raised to HTML island 27 KiB raw (26,872 B observed) and TSX island 36 KiB raw (35,907 B observed), gzip caps unchanged; no new dependencies | Closes GLM-0175 review notes so server template evaluation and native TSX client rendering agree for object key order, brace strings, prototype-safe class maps, and boolean child omission; caps cover the small canonicalization helpers |
| 200 | Transition effect runtime edge cases (2026-12-31) | Reduced-motion `after`/`animationend` follow-ups schedule through a zero-delay timer with pending-cleanup registration instead of dispatching synchronously, so self-rescheduling transitions cannot overflow the stack; `updateHistoryUrl` catches `pushState`/`replaceState` `SecurityError`s and logs them so later effects continue; both mount paths preserve pending timers/listeners across no-op messages (same model/state reference with no effects) and clear them only on state-changing or effect-bearing transitions and unmount; `request` form reading encodes repeated names and multi-select options as ordered `BridgeField` entries (`encodeBridgeForm` third parameter, `BridgeSubmitOptions.fields`), and boolean guards accept only boolean `disabled`/`checked` properties before attribute fallback; tests in `island_effects_test.ts` and `bridge_test.ts` cover reduced-motion loops/cancellation, history failure isolation, pending retention on both paths, repeated/multi-select encoding and non-boolean guards; docs updated; per-usage runtime budgets raised to 27 KiB raw HTML island / 36 KiB raw TSX island (observed full runtime 37,236 B raw / 14,829 B gzip, HTML island 26,877 B / 10,622 B, TSX island 35,965 B / 14,236 B) | GLM review of insular-0174 found synchronous reduced-motion recursion, unguarded history URL exceptions, no-op messages cancelling pending effects and a single-value form record limitation; fixes keep both mount paths identical without new dependencies |
| 201 | JS bundle scanner and usage-report hardening (2026-12-31) | `js_bundle::strip_module_borders` now scans JavaScript tokens with regex-literal awareness (character classes, escapes, flags and token-context regex-versus-division decisions, with multibyte identifiers and punctuation advanced by scalar width), and `skip_literal` skips escaped UTF-8 characters by scalar width; current salt and motion bundle outputs are byte-identical before and after the change. `scripts/usage-report.mjs` derives the `html-island` closure from `island.js` plus the direct runtime imports of a generated HTML island view read from `tests/fixtures/html-island.view.js`, kept equal to `generate_view` plus runtime-import rewriting by a Rust test, and rejects unknown runtime modules in any closure; measured footprints stay 7 modules 26,584 B/10,519 B gzip for HTML islands, 10 modules 35,619 B/14,118 B gzip for TSX islands and 36,890 B/14,711 B gzip for the full runtime. Handwritten island `.js`/`.ts`/`.tsx` sources are documented and tested as UTF-8 text (invalid UTF-8 yields a located `cannot read island ...` diagnostic and no script), while CSS and runtime module assets remain byte copies; docs, `research/runtime-size.md` and card insular-0177 evidence were aligned with merged HEAD numbers | Lexical regex/division context and char-boundary escape skipping keep concatenated feature bundles from desynchronizing on regex content without new dependencies; a fixture tied to the view codegen by a Rust test prevents the per-usage report from silently undercounting generated view imports; the UTF-8 read contract is explicit because import rewriting and TSX compilation operate on strings |
| 202 | Merged runtime footprint for cards 0165, 0178, 0179, 0180 and 0181 (2026-12-31) | Merging the review-note cards raises the observed TSX-island gzip footprint to 14,492 B, so its gzip cap moves from 14 KiB to 15 KiB (raw cap stays 36 KiB); full runtime is 37,768 B raw / 15,085 B gzip against the existing 37 KiB/15 KiB caps, HTML island is 27,227 B raw / 10,773 B gzip against 27 KiB/11 KiB, and TSX island raw is 36,497 B against 36 KiB | Combined runtime grows by a few hundred bytes beyond any single card measurement; one KiB gzip headroom covers the combined lifecycle, event, binding and effect fixes without exceeding the full-runtime budget |

---

## 12. Decision ledger (all confirmed)


Revision 2 (2026-11-04) closed every open question. A1–A10 are resolved below; the site defaults chosen during that revision are recorded in §11 rows 33–49. Do not reopen these silently — append to §11 with a date and a reason.

| # | Question | Resolution | Where |
|---|---|---|---|
| A1 | Lenient vs strict expression evaluation | Expressions are lenient (missing → `Null`); strict checking applies to page/layout prop roots only | §4.5, §7.7, §11 row 42 |
| A2 | Directory macro syntax | `components!("components" as ui)`, module name required (0.2) | §5.3, §11 row 2 |
| A3 | `:island` value type | Bare name literal, not an expression | §4.11, §11 row 18 |
| A4 | Kebab-to-snake prop normalization | Yes (`user-name` → `user_name`) | §4.8 |
| A5 | Standard HTML tag stem collision | Hard error (`input.html` rejected) | §4.12 |
| A6 | `class`/`style` merge order | Component first, caller second | §4.8 |
| A7 | JSON location | `insular_core::json`, zero-dep, reused by CLI, site data, and islands | §5.1, §7.4, §7.11 |
| A8 | `try_render` in v0.1 | No. Lenient render plus `Site::check` diagnostics cover debugging; the 0.2 parity harness covers comparison. Add it only if a real need appears | §4.5, §8.3, §11 row 48 |
| A9 | `#[derive(Debug)]` on builders | No (0.2) | §5.2 |
| A10 | Doctype casing | Preserve source verbatim | §4.10 |

If a new question appears, add it here with a recommended default and the ticket it blocks; resolve it before that ticket starts.

---

## 13. Risks and mitigations


| Risk | Impact | Mitigation |
|---|---|---|
| Destructive clean deletes user files | Data loss | §7.8 refusal list (site root/parent, outside root, `.git`, filesystem root/home); default-clean is tested against every refusal case |
| A failed analysis truncates a good site | Broken deploys | Analysis completes before cleaning and before the first write; an analysis error leaves `out` untouched |
| The site layer and the interpreter drift | Pages rendering differently from components | One analyzer and one interpreter; site tests assert on `Site::build`, never a second render path |
| URL mapping collisions overwrite pages | Silent data loss | Two sources mapping to one output is a build error naming both |
| Scope creep toward a full SSG | v0.1 never ships | §2 OFF list is explicit; collections, dynamic routes, asset hashing, and Markdown are in scope with bounded tickets; new ideas go to §18 |
| The dev server grows into an app framework | Bloat and support burden | `dev` serves `out/` and reloads; `gallery` never executes user logic |
| Untyped props hide mistakes | Blank spots in the built HTML | Strict page/layout prop checking, the `null`-means-supplied convention, and preview props |
| Attribute namespace collisions | Surprising output | Colon directives; reserved-name errors; HTML-tag stem rejection |
| Extracting `mrk-html` destabilizes `mrk-pdf` | Broken releases | Migrate in one PR with the full `mrk-pdf` suite green; keep a compatibility `parse()` |
| HTML entity normalization changes bytes | Snapshot churn | Document normalization; golden tests assert the normalized output |
| 0.2 codegen diverges from the interpreter | Silent bugs | Parity is a release gate for 0.2, not an optional test |
| New component files do not trigger Rust rebuilds (0.2) | Confusing dev loop | Document `cargo:rerun-if-changed`; scaffold it in 0.2; `dev`/`gallery` watch files in v0.1 |

---

## 14. Conventions


### Styleguide rules (apply to all code, including generated code)

1. Blank line before and after every block (`if`, `match` arms with blocks, loops).
2. Enums over booleans for states and modes.
3. Pure functions where possible; table-driven tests covering every case.
4. No nested `if` clauses; extract a named predicate or dispatch on an enum.
5. Depend on interfaces/adapters, not third-party implementations.
6. Contracts and deterministic acceptance criteria before implementation (this document).
7. Group related functionality in modules/types; no loose function sprawl.
8. `match` over a single value with more than two cases; exhaustive, with a `default` that asserts.

### Rust conventions

- `#![deny(missing_docs)]` on public crates.
- `#![forbid(unsafe_code)]` in `insular-core`, `insular`, `insular-macros`, and `mrk-html`.
- `rustfmt` defaults.
- Public enums are `#[non_exhaustive]` where future variants are plausible (`Value` is an exception; it is a closed data model).
- Errors implement `std::error::Error` and `Display`.
- No `unwrap()`/`expect()` in library code paths reachable from user input.
- Table-driven tests for parsers, evaluators, and analyzers.

### Site conventions

- All paths are relative to the site root until the final write. Convert to absolute only at the filesystem boundary.
- `PathBuf` internally; `/`-joined `String` for `page.path` and `page.url`, on every platform.
- Sorted traversal everywhere; never let `HashMap` iteration order reach output or diagnostics.
- Every output path is validated to stay inside `out` immediately before writing.
- Diagnostics carry `PathBuf` plus 1-based line and column; the CLI is the only place that formats snippets.

### Dependency policy

| Crate | Allowed |
|---|---|
| `mrk-parse-html` | no third-party crates; `mrk` (first-party) only |
| `insular-core` | `mrk`, `mrk-parse-html` |
| `insular` | `insular-core`, `mrk`, `oxc_allocator`, `oxc_codegen`, `oxc_minifier`, `oxc_parser`, `oxc_semantic`, `oxc_span`, `oxc_transformer`, `image`, `ravif`, `notify`/`tokio` (optional, behind `watch`) |
| `insular-macros` (0.2) | `insular-core`, `proc-macro2`, `quote` |
| `insular-cli` | anything reasonable (`axum`, `notify`, …) |
| dev-dependencies | prefer none; `trybuild` allowed in 0.2 |

### Git and release

- MIT license, `LICENSE-MIT` at the workspace root and in each publishable crate; per-crate READMEs included in packages.
- Edition 2024, MSRV 1.99.1, `rust-version = "1.99.1"` in every crate.
- Conventional, imperative commit subjects.
- `crates.io` metadata: description, repository, homepage, keywords, categories.
- Semver: `0.x` until the authoring syntax stabilizes.

---

## 15. Repository layout (target)


```
insular/
├── Cargo.toml                 # [workspace] + [workspace.dependencies]
├── AGENTS.md                  # short working agreement for agents
├── PLAN.md                    # this file
├── LICENSE-MIT
├── README.md
├── rust-toolchain.toml
├── scripts/
│   └── check.sh
├── crates/
│   ├── insular-core/
│   │   └── src/
│   │       ├── lib.rs         # re-exports; crate docs
│   │       ├── value.rs       # Value, Props, conversions
│   │       ├── json.rs        # zero-dep encode/decode
│   │       ├── expr/          # lexer, parser, eval
│   │       └── template/      # analyzer, interpreter, slots, errors
│   ├── insular/
│   │   ├── src/
│   │   │   ├── lib.rs         # facade: re-export core, Site
│   │   │   └── site/          # config, pages, layouts, urls, build, clean
│   │   └── tests/
│   │       ├── fixtures/      # interpreter golden cases
│   │       ├── site/          # whole-site build cases
│   │       └── errors/        # analyzer diagnostic corpus
│   ├── insular-cli/
│   │   └── src/
│   │       ├── main.rs        # arg parsing, exit codes
│   │       ├── check.rs
│   │       ├── build_cmd.rs
│   │       ├── new.rs
│   │       ├── dev.rs
│   │       └── gallery.rs
│   └── insular-macros/        # 0.2 only; not created in v0.1
├── examples/
│   └── site/                  # checked-in static site (worked example, §16)
│       ├── insular.json
│       ├── pages/
│       ├── layouts/
│       ├── components/
│       ├── data/
│       └── static/
```

All fixtures live under `crates/insular/tests/` (interpreter golden files, whole-site builds, analyzer diagnostics); there is no second fixture root. `insular-core` keeps only inline unit tests, so the fixtures exercise the public facade exactly as a user would.

All external dependencies use registry versions:

```toml
[workspace.dependencies]
mrk = "0.11.1"
mrk-parse-html = "0.1.0"
mrk-components = "0.1.0"
mrk-css = "0.2.1"
insular-core = { path = "crates/insular-core", version = "0.6.0-alpha.11" }
insular = { path = "crates/insular", version = "0.6.0-alpha.11" }
insular-macros = { path = "crates/insular-macros", version = "0.6.0-alpha.11" }
insular-lsp = { path = "crates/insular-lsp", version = "0.6.0-alpha.11" }
```

All workspace crates (`insular-core`, `insular`, `insular-macros`, `insular-cli`, `insular-email`, `insular-lsp`) are published as `0.6.0-alpha.11`; `mrk-parse-html`, `mrk-components`, `mrk-css`, and `mrk-ir` are co-owned first-party crates.

---

## 17. How to resume this work


Current status:

- [x] Specification complete (revision 3, 2026-11-05).
- [x] M0 — shared parser (`mrk-html`, migrate `mrk-pdf`).
- [x] M1 — core model and interpreter.
- [x] M2 — site model.
- [x] M3 — CLI.
- [x] M4 — docs (T4.1–T4.3); T4.4 publishing paused.
- [x] M5 — Codegen.
- [x] M6 — Parity.
- [ ] M7 — 0.2 release.
- [x] M8.1 — JS runtime.
- [x] M8.2 — static-shell JS view codegen.
- [x] M8.3 — directive-aware JS view codegen.
- [x] M8.4 — island asset pipeline.
- [x] `insular gallery` command and `examples/gallery`.
- [x] T3.9 — `insular test` component snapshot harness.
- [x] Versioned components, `:version` directive, `insular component package`, `insular component add`.
- [x] `insular component generate` scaffold.
- [x] T9.1 — `insular component clone`.
- [x] M11 — Nested component directories and aliasing (T11.1–T11.5).
- [x] M10 — Design-system theming (T10.1–T10.4).
- [x] T9.2 — `insular test` polish.
- [x] M9 — CLI improvements.
- [x] M12 — Deterministic CLI surface (T12.1–T12.5).
- [x] M13 — Developer experience (T13.1–T13.2).
- [x] M14 — Component lifecycle updates (T14.1–T14.3).
- [x] M15 — Static-site enhancements (T15.1–T15.4).
- [x] M24 — modularize large source files (T24.1–T24.6).
- [x] Markdown content pages render Insular components (raw HTML imports/tags, mapped diagnostics, markdown-only asset scan; insular-0129).
- [x] Dev watch/build loop exposed as `insular::dev::watch` with `insular dev` and `--no-serve` as wrappers (insular-0136).
- [x] Render metadata and salt bundle helpers exposed without the `site` feature (`view_engine::metadata_from_nodes` / `metadata_from_html`, `insular::salt_assets`) (insular-0137).
- [x] Runtime component discovery recognises `.ts` siblings over `.js`, reports the script source via `SiblingJs`, and `ViewEngine::component_assets` returns it (insular-0139).
- [x] Declarative motion components (`<motion>` / TSX `Motion`, built-in `insular:motion` import, tree-shaken `motion-<hash>.js`, tween/spring/gestures/enter/exit, reduced-motion safety, gallery fixture and e2e coverage; insular-0169).

Steps:

1. **Read this file fully.** Sections 11 and 12 are the contract; do not silently change them.
2. **Check the current milestone** in section 10 and `git log`. M3 is done; M4 T4.4 is paused; M5/M6 are done; M8/M9/M11/M12/M13/M14/M15 are done; `insular gallery`, `insular test`, versioned components, `insular component add`/`package`/`generate`/`clone`/`update`/`downgrade` are done; M7 release remains pending.
3. **Run the checks** that apply:

   ```sh
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cargo doc --workspace --no-deps
   cargo machete
   scripts/check.sh
   ```

4. **Load skills**: `coding-styleguide` (mandatory), `rust`, `software-architecture`, `research` when evaluating options.
5. **Before a ticket**, restate its acceptance criteria from section 9 as failing tests. Site tickets use §9.8.
6. **After a ticket**, mark it done in section 10, record any divergence in section 11, and update the status list above.
7. **If blocked by a new decision**, pick a default, append a row to section 11 with the date and reason, and continue. Do not stall.
8. **Do not expand scope.** If an idea is good but out of scope, add it to section 18 instead of implementing it.

### Definition of ready for any ticket

- Its acceptance criteria exist in section 9.
- Its dependencies (crates, `mrk-parse-html`, MSRV) are available.
- It does not contradict a §11 decision or a §12 resolution.
- Site tickets depend on M1; codegen tickets depend on v0.1 shipping, not just M1.

---

## 18. Deferred ideas (do not implement without a new ticket)


These are not currently scheduled. Ideas that have been implemented (e.g. `insular test`, salt scope, per-page bundles, `insular component add`) are removed from this list and recorded in §9 and §11.

- Elm architecture with JS/TS: island runtime, message loop, virtual DOM, SSR hydration.
- Scoped slots (callee passes data to caller content).
- Typed prop structs and declaration blocks.
- `:bind:attr` spreading and `class:name` / `style:` bindings (TSX class arrays/maps are supported through expression literals; these HTML directive bindings remain deferred).
- Function helpers in expressions (`upper()`, `join()`, `default()`).
- Arithmetic and string concatenation in expressions.
- Literal `<template>` / `<slot>` passthrough (`:literal`).
- Localization / message catalogs and multi-language routing.
- Drafts, scheduled publishing, and pagination.
- RSS and Open Graph generation.
- CSS scoping (implemented in decision 130; critical CSS extraction remains deferred).
- Incremental builds.
- Custom per-directory 404 pages and redirect files.
- Framework adapters (`axum`, `actix-web`, `rocket`).
- Incremental / watch mode inside a running Rust app.
- A production `serve` command; `gallery` and `dev` are development tools only.
- HTML5 spec error recovery.
- Streaming rendering.
- Web Components / Shadow DOM output.
- Custom user-defined salt actions.
- Salt click modifiers (`@click[shift]`).
- Visual screenshot regression testing (Chromatic-style) for gallery/component previews.
- Standalone `.svg` output: XML declaration, `xmlns` namespace, self-closing syntax, no HTML-only content.
- Motion drag and momentum, scroll-linked progress (`scroll`), and layout/shared-layout FLIP (`layout`, keyed reorder measurement) are deferred slices after insular-0169; the component config and analyzer currently report located "deferred motion slice" diagnostics for `drag`/`whileDrag`/`scroll`/`layout` so they are not silently ignored. The follow-up should add optional `drag`, `scroll`, and `layout` motion feature modules (tree-shaken like spring/gesture/presence) and tests for pointer drag with momentum, ScrollTimeline/scroll progress, and keyed FLIP reorder in the island patcher.



