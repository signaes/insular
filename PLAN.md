# insular — Plan

**Status:** M3 done; M4 T4.4 paused; M5/M6 done; M8 done; `insular gallery` shadcn POC hydrates islands; `insular test` added; versioned components + `insular component add`/`package` done; `insular component generate` done; TypeScript component/island siblings transpiled to JavaScript at build/package time; M9/M10/M11/M12/M13/M14/M15/M16 done; M17 (Path 2 — Rust backend integration) done; M18 (markdown/collections in ViewEngine) done; M19 (islands/salt in dynamic backend responses) done; M20 done; M21 done; **M22 done** (`mrk-components`/`mrk-ir` wired, `insular-macros` rewrite to static builders, parity harness, `mrk-css` opt-in integration, version bumped to `0.3.0`).
**Date:** 2026-11-08 (revision 35 — M22 completed; `mrk-css` opt-in CSS validation and design-token generation added).
**Current milestone:** M22 complete — v0.3 compile-time codegen with `mrk-*`.
**Repo state:** workspace with `crates/insular-core`, `crates/insular`, `crates/insular-cli`; `mrk-html` is a sibling checkout at `../mrk-html`.

This file is the single source of truth for what `insular` is, what was decided, and how to resume the work. Any agent picking this up should read this file end to end before writing code.

---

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

- CSS bundling or minification. Component `.css` siblings and `static/` are emitted as-is after hashing.
- JavaScript minification or bundling beyond per-page salt bundles and per-island view modules.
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

## 4. Authoring format

### 4.1 File layout and imports

An import is a `<link>` element whose `rel` is exactly `insular-import`. Imports are metadata, not content: they sit at the top level of a fragment or as a direct child of `<head>` in a full document, and they never reach the output.

```html
<link rel="insular-import" href="./avatar.html">
<link rel="insular-import" href="./badge.html">

<article class="card">
  <avatar size="32"></avatar>
  <badge label="new"></badge>
</article>
```

Rules:

- `rel` must be exactly the single token `insular-import`, compared ASCII case-insensitively as HTML defines `rel`. Any other `rel` — `stylesheet`, `prefetch`, and so on — stays a literal `<link>` in the output. A `rel` that carries `insular-import` alongside other tokens is a compile error, not a literal.
- `href` is required and resolved relative to the importing file.
- Imports are **not** transitive. If `card.html` imports `avatar.html`, a file that imports `card.html` does **not** gain `<avatar>`.
- Duplicate stems in one file are a compile error (ambiguous tag).
- A missing file is a compile error at the importing file's line.
- `.html` extension is required; the stem becomes the tag name.
- `<link>` is void. An import with children or a closing tag is a compile error.
- Placement is limited to the top level of a fragment or a direct child of `<head>` in a full document.
- The whole import line — indentation and line ending included — is removed from the output. An import that shares a line with other content is a compile error.

Note: an import `<link>` at the top of a fragment is misplaced metadata as far as HTML validators and editor language servers are concerned. The line is stripped before output, so the generated HTML is valid; the warning is authoring-time noise only.

### 4.2 Tag resolution and naming

| Rule | Example |
|---|---|
| File stem, lowercased, is the tag name | `user-card.html` → `<user-card>` |
| Rust type is PascalCase of the stem | `user-card.html` → `UserCard` |
| Directories become Rust modules | `forms/input.html` → `ui::forms::Input` |
| Tags are file-scoped | Two different files may import different `card.html` |
| Only imported stems are components | `<div>`, `<span>`, `<my-thing>` stay literal |
| Stem must not collide with a standard HTML element | `input.html` is rejected; rename to `text-input.html` |
| Reserved stems | `slot`, `template`, any `insular-*` |
| Component tags may or may not contain a dash | `<card>` is valid |

If a tag matches an imported stem, it is a component invocation. Otherwise it is emitted as a literal element, even if it looks like a custom element.

### 4.2.1 Versioned components

A component may be versioned so multiple releases coexist and callers can pin a version with `:version`.

Layout:

```
components/<name>/
├── manifest.json          # { "name": "button", "version": "1.0.0" }
├── <name>.html            # source of truth during local development
├── <name>.css
├── <name>.js
└── dist/
    └── v<version>/
        ├── manifest.json  # { "name": "button", "version": "1.0.0", "files": { "button.html": "<sha256>", ... } }
        ├── <name>.html
        ├── <name>.css
        └── <name>.js
```

Rules:

- A directory containing `manifest.json` is a **versioned component root**.
- `<link rel="insular-import" href="./button">` resolves the directory:
  - If `button/manifest.json` exists, the tag is `<button>` and the component is versioned.
  - Otherwise, if `button/button.html` exists, it is an ordinary directory component.
  - Otherwise it is a compile error.
- `<button>` (no `:version`) uses the root `<name>.html` when it exists; otherwise it uses `dist/v<default>/<name>.html` where `<default>` comes from the root `manifest.json`.
- `<button :version="2.0.0">` uses `dist/v2.0.0/<name>.html`.
- `:version` on a non-versioned component is a compile error.
- A missing version directory is a compile error.
- The version manifest in `dist/v<version>/` records SHA-256 hashes of the files. `insular component add` verifies these hashes; a mismatch is an error.

### 4.3 Invocation, children, and slots

```html
<card user="{{ user }}">
  <p>Default slot content</p>

  <template slot="footer">
    <a href="/users/{{ user.id }}">Profile</a>
  </template>
</card>
```

- Non-`<template slot="…">` children fill the **default slot**.
- `<template slot="name">` children fill the **named slot**.
- Multiple fillers for the same slot are concatenated in source order.
- `<template>` **without** `slot` is a **fragment wrapper**: it renders its children only, with no element of its own. It may carry `:if`/`:each`.
- A component with no `<slot>` in its definition discards caller children with a compile error (not silent).
- Slot content is evaluated in the **caller's** scope.
- Slot fallback (the `<slot>` element's children) is evaluated in the **callee's** scope, only when the caller supplies nothing.
- Slot definitions accept only `name`; other attributes are a compile error.
- Scoped slots are explicitly out of scope.

Definition side:

```html
<article class="card">
  <header><h2>{{ title }}</h2></header>

  <div class="card__body">
    <slot>No content provided.</slot>
  </div>

  <footer>
    <slot name="footer"><small>Default footer</small></slot>
  </footer>
</article>
```

### 4.4 Directives

Directive attributes are consumed at compile time and never appear in output. Values are expressions unless stated otherwise.

| Attribute | Applies to | Value | Semantics |
|---|---|---|---|
| `:each` | element or `<template>` | `item in expr` or `(item, index) in expr` | Repeats the element once per item. No index binding is implicit; name it explicitly if needed. Non-list values produce zero iterations. `:each` runs before `:if`. |
| `:if` | element or `<template>` | expression | Renders the element only when the value is truthy. |
| `:else-if` | sibling of `:if`/`:else-if` | expression | Continues an adjacency chain. |
| `:else` | sibling of `:if`/`:else-if` | none (bare) | Renders when the preceding chain did not. |
| `:html` | element | expression | Replaces children with unescaped HTML. Explicit raw escape hatch. Element must have no children. |
| `:island` | component invocation | island name literal | Stamps `data-insular-island="name"` and `data-insular-props="<json>"` on every component root. Stripped from component props. |
| `:version` | component invocation | version literal (e.g. `"1.0.0"`) | Overrides the default version of a versioned component. Stripped from component props. |

`:if` / `:else-if` / `:else` chain rules:

- The chain must be a contiguous sequence of sibling elements (whitespace and comments allowed between them).
- `:else-if` must follow an `:if` or another `:else-if`.
- `:else` must be the last element of a chain.
- An `:else` with no preceding `:if` is a compile error.

Directive validation matrix (compile-time errors):

| Situation | Result |
|---|---|
| `:html` with child nodes | error |
| `:html` on `<template>` | error |
| `:each` value missing `in` | error |
| `:each` binding shadows an existing binding | allowed; inner scope wins |
| `:island` on a literal HTML element | error |
| `:island` on a component that has multiple roots | allowed; stamps every root |
| `:version` on a literal HTML element | error |
| `:version` on a non-versioned component | error |
| `:version` referencing a missing version directory | error |
| Unknown `:foo` attribute | error (reserved namespace) |
| `:else` out of chain | error |

Attributes outside the `:` namespace are ordinary HTML attributes. On a component invocation they become props (see 4.8), except the forwarding set.

### 4.5 Expressions

Grammar (EBNF-ish):

```
expr     := or
or       := and ( "||" and )*
and      := cmp ( "&&" cmp )*
cmp      := coalesce ( ( "==" | "!=" | "<" | "<=" | ">" | ">=" ) coalesce )?
coalesce := unary ( "??" unary )*
unary    := "!" unary | primary
primary  := literal | path | "(" expr ")"
path     := IDENT ( "." ( IDENT | INT ) )*
literal  := STRING | NUMBER | "true" | "false" | "null"
```

- `IDENT`: `[A-Za-z_][A-Za-z0-9_]*`.
- `INT`: decimal digits. `NUMBER`: integer or float with a dot.
- `STRING`: single- or double-quoted, with `\\`, `\"`, `\'`, `\n`, `\t`.
- Path indices: `items.0.name` (dot + integer).
- No arithmetic, no function calls, no method calls, no assignment.
- `??` returns the right operand when the left is `Null`.

Truthiness (used by `:if`):

| Value | Truthy? |
|---|---|
| `Null` | no |
| `Bool(b)` | `b` |
| `Int(0)` / `Float(0.0)` | no |
| `Str("")` | no |
| `List([])` / `Map({})` | no |
| everything else | yes |

Equality: same-type values compare normally; `Int` and `Float` compare numerically when both are numbers; different types are never equal.

Stringification (`{{ }}` in text):

| Value | Output |
|---|---|
| `Null` | empty string |
| `Bool` | `true` / `false` |
| `Int` / `Float` | decimal, shortest round-trip |
| `Str` | itself |
| `List` / `Map` | compact deterministic JSON |

Missing values are **lenient**, not errors:

- Missing path segment → `Null`.
- Path access on a non-map/non-list → `Null`.
- `:each` over a non-list → zero iterations.
- Comparison of incompatible types → `false`.

This keeps `render() -> String` infallible, and it is the only evaluation mode in both versions. There is no `try_render()` (A8). Typos in a page are caught by the site layer instead: `Site::check` reports unknown page-prop roots with `file:line:col` (§7.7), and `insular check` prints them.

### 4.6 Interpolation and escaping

Two interpolation contexts:

```html
<p>Hello {{ user.name }}, you have {{ count }} messages.</p>
<a href="/users/{{ user.id }}?tab={{ tab }}">Profile</a>
```

Rules:

- `{{ expr }}` works in text nodes and attribute values.
- Multiple interpolations per text node or attribute value are allowed.
- Interpolated values are escaped by `mrk` at render time (`&`, `<`, `>`, `"`).
- Literal text is decoded from HTML entities by the parser, then re-escaped on render, so `&#8212;` normalizes to `—`.
- `:html` is the only inline raw path. `mrk::Node::Raw` is available from Rust.
- A **single** interpolation occupying the **whole** attribute value preserves the value type for component props:
  `<card user="{{ user }}">` passes the list/map, not a string.
- A **mixed** attribute value (literal text plus interpolation) always produces a string.
- Forwarded HTML attributes (`class`, `id`, `style`, `data-*`, `aria-*`) always stringify.

Attribute emission semantics for component props and forwarded attributes:

| Evaluated value | Attribute output |
|---|---|
| `Null` | omit the attribute |
| `Bool(false)` | omit the attribute |
| `Bool(true)` | bare attribute (e.g. `disabled`) |
| `Str`, numbers | escaped value |
| `List`, `Map` | compact JSON, escaped |

### 4.7 Scopes

- A component body sees only its own props and any `:each` bindings.
- There are no globals, no imports leaking into expressions, no implicit `this`.
- Slot content sees the caller's props and the caller's `:each` bindings.
- Slot fallback sees the callee's props.
- `:each` bindings shadow props of the same name inside the repeated element.

### 4.8 Props and attribute forwarding

On a component invocation, attributes are classified:

| Attribute | Becomes |
|---|---|
| `class`, `id`, `style` | forwarded to every component root |
| `data-*`, `aria-*` | forwarded to every component root |
| `:island` | island metadata, not a prop |
| any other attribute | a prop |

Prop name normalization:

- `user-name="x"` → prop `user_name` (kebab to snake).
- `disabled` (bare) → `Value::Bool(true)`.
- `title="Hi"` → `Value::Str("Hi")`.
- `count="{{ n }}"` → whatever type `n` has.
- Supplying both `user-name` and `user_name` is a compile error.

Forwarding merge rules:

| Attribute | Rule |
|---|---|
| `class` | concatenate: component class first, caller class second, single spaces |
| `style` | concatenate: component style first, caller style second, `; ` between non-empty parts |
| `id` | caller wins |
| `data-*`, `aria-*` | caller wins on key conflict |

Forwarding applies to **every top-level element** in the component file (multiple roots allowed). If a component has a single root, that is the only target. Full-document components forward onto `<html>` (not `<body>`), unless the component explicitly consumes the attribute as a prop.

### 4.9 Whitespace

- Source whitespace is preserved exactly, including indentation and blank lines.
- Import lines are the one exception: the whole line, indentation and line ending included, is removed (see §4.1).
- Directives and template-only attributes are removed; their surrounding whitespace stays.
- `:each` repeats only the element, not the whitespace text nodes around it.
- Full documents preserve the doctype and all whitespace.
- No minifier in v0.1. A future `insular build --minify` may be added.

### 4.10 Full documents

A component file may be a complete document:

```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <link rel="insular-import" href="./site-nav.html">
    <meta charset="utf-8">
    <title>{{ title }}</title>
  </head>
  <body>
    <site-nav></site-nav>
    <slot></slot>
  </body>
</html>
```

- The parser keeps the doctype as `Node::Raw("<!DOCTYPE html>")`.
- `nodes()` returns the doctype node followed by the `<html>` element.
- `render()` concatenates them in order.
- Attribute forwarding targets `<html>`.
- Partial documents (`<html>` without doctype, or `<body>` alone) are allowed.
- Imports may be direct children of `<head>`; the line is removed from output and the component resolves normally.
- In a site, a page or layout may be a full document too. A full-document page cannot be wrapped in a layout (§7.5).

### 4.11 Islands

```html
<card :island="user-card" user="{{ user }}">
  <p>Hello</p>
</card>
```

Output:

```html
<article class="card" data-insular-island="user-card" data-insular-props="{&quot;user&quot;:{&quot;id&quot;:7,&quot;name&quot;:&quot;Ada&quot;}}">
  <p>Hello</p>
</article>
```

- `data-insular-island` is the mount selector for the JS runtime.
- `data-insular-props` is the **whole props bag** of that invocation, serialized as compact deterministic JSON (`BTreeMap` order).
- `mrk` escapes the attribute value on render; browsers decode it back when reading `dataset.props`.
- `:island` takes a name literal, not an expression.
- Optional `:island-props="expr"` to override the serialized bag is deferred.
- In M8.4, a site build emits `out/islands/<name>.view.js` from the invoked component's template and copies optional `<component>.js`/`css` siblings to `out/islands/<name>.js`/`css`.

### 4.12 Reserved names and escape hatches

| Name | Status |
|---|---|
| `<slot>` | reserved for slot definitions |
| `<template>` | reserved for slot fillers and fragments |
| `<link rel="insular-import">` | reserved for imports |
| `<insular:*>` | reserved for future directives |
| `:foo` attributes | reserved; unknown ones are compile errors |
| Standard HTML tag stems | cannot be imported as components |

Escape hatches:

- Literal `<template>` output: not supported. Deferred `:literal` attribute (§18).
- Literal `<slot>` output: not supported. Deferred.
- Raw HTML: `:html` or `mrk::Node::Raw`.

---

## 5. Rust API

### 5.1 Runtime types (`insular-core`, re-exported by `insular`)

```rust
pub use mrk::{Element, Node, Renderable, nodes, render};

pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Cow<'static, str>),
    List(Vec<Value>),
    Map(BTreeMap<String, Value>),
}

pub type Props = BTreeMap<String, Value>;

pub struct Slots {
    pub default: Vec<Node>,
    pub named: BTreeMap<String, Vec<Node>>,
}

pub struct Diagnostic {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

pub struct TemplateError {
    pub diagnostics: Vec<Diagnostic>,
}
```

`Diagnostic` is the single diagnostic type in the project. `TemplateError` is a non-empty list of them (a parse can report several). Both live in `insular-core`; `insular` re-exports them.

Required conversions:

- `From<&'static str>`, `From<String>`, `From<Cow<'static, str>>`
- `From<bool>`, `From<f64>`, `From<f32>`
- Integers: `From<i8>`, `From<i16>`, `From<i32>`, `From<i64>`, `From<isize>`, `From<u8>`, `From<u16>`, `From<u32>`
- `TryFrom<u64>` and `TryFrom<usize>` → `Value::Int` when the value fits `i64`, `Err(ValueError::OutOfRange)` otherwise. There is deliberately **no** `From<usize>`: `usize::MAX > i64::MAX`, so a lossless `From` cannot exist. Call sites write `Value::try_from(n)?`; this is a known papercut, documented in the crate docs.
- `From<Option<T>> where T: Into<Value>` → `Null` for `None`
- `From<Vec<T>> where T: Into<Value>`
- `From<BTreeMap<String, Value>>`
- `Value::get(&self, key: &str) -> Option<&Value>` and `Value::index(&self, i: usize) -> Option<&Value>`; the evaluator maps `None` to `Null` (§4.5). There is no borrowed `Null` sentinel.
- `Value::to_json(&self) -> String` and `Value::from_json(&str) -> Result<Value, JsonError>` (zero-dep, deterministic; implemented in `insular_core::json`)
- `value!` macro for map/list literals

### 5.2 Generated component builder (0.2)

For `components/card.html`, the macro generates (shape, not exact tokens):

```rust
pub mod ui {
    pub struct Card {
        props: insular::Props,
        slots: insular::Slots,
    }

    impl Card {
        pub fn new() -> Self;

        // One setter per inferred prop, in first-appearance order.
        pub fn user(self, value: impl Into<insular::Value>) -> Self;
        pub fn title(self, value: impl Into<insular::Value>) -> Self;

        // Dynamic escape hatch.
        pub fn prop(self, name: impl Into<String>, value: impl Into<insular::Value>) -> Self;

        // Slots.
        pub fn child(self, node: impl Into<insular::Node>) -> Self;
        pub fn children<I, N>(self, nodes: I) -> Self
        where
            I: IntoIterator<Item = N>,
            N: Into<insular::Node>;
        pub fn slot<I, N>(self, name: impl Into<String>, nodes: I) -> Self
        where
            I: IntoIterator<Item = N>,
            N: Into<insular::Node>;

        // Output.
        pub fn nodes(&self) -> Vec<insular::Node>;
        pub fn render(&self) -> String;
    }

    impl Default for Card { /* new() */ }
    impl insular::Renderable for Card { /* render() */ }
    impl From<Card> for Vec<insular::Node> { /* nodes() */ }
}
```

Prop inference:

- Scan every expression in the component body.
- Collect root identifiers that are **not** bound by an enclosing `:each` and not introduced by a slot definition.
- Emit one setter per identifier, in first-appearance order.
- Identifiers that are not valid Rust identifiers, or that would collide with builder methods (`new`, `prop`, `child`, `children`, `slot`, `nodes`, `render`), get no setter; they remain reachable through `.prop()`.
- Rust keywords use raw identifiers (`fn r#type`).
- Duplicate inferred names collapse into one setter.
- Missing props are `Null` at render time; there are no required props in the 0.2 builder API.

The builder is intentionally not `#[derive(Debug)]`; add it only if it stays cheap.

### 5.3 Directory macro (0.2)

```rust
insular::components!("components" as ui);
```

- Path is relative to `CARGO_MANIFEST_DIR`.
- `as <ident>` names the generated module and is required (avoids collisions and makes the call site explicit).
- Every `.html` under the directory is compiled, recursively.
- Directory structure becomes nested modules.
- Imports are resolved by the macro itself; each file's import scope is independent.
- The macro emits `const _: &str = include_str!(...)` for every file so cargo recompiles on edit.
- Adding or removing files does **not** trigger a rebuild by itself. The recommended `build.rs` is one line: `println!("cargo:rerun-if-changed=components");`. The 0.2 scaffold adds it; v0.1 has no `build.rs`.

Generated module per directory:

```rust
pub mod ui {
    pub mod forms {
        pub struct Input { /* … */ }
    }

    pub struct Card { /* … */ }
}
```

### 5.4 Interpreter API

The interpreter is a first-class public API. It backs `insular build`, `insular dev`, `insular gallery`, the golden tests, and (in 0.2) the parity tests:

```rust
pub struct Template { /* parsed + analyzed */ }

impl Template {
    // `origin` is the file path used for diagnostics and to resolve imports;
    // it does not have to exist on disk.
    pub fn parse(source: &str, origin: &Path) -> Result<Self, TemplateError>;
    pub fn parse_file(path: &Path) -> Result<Self, TemplateError>;
    pub fn nodes(&self, props: &Props, slots: &Slots) -> Vec<Node>;
    pub fn render(&self, props: &Props, slots: &Slots) -> String;
    pub fn props(&self) -> &[String]; // inferred prop names
}
```

- `parse_file` is `parse(&read_to_string(path)?, path)` plus the I/O error.
- `origin` exists so an in-memory snippet can still import real files and produce real spans.

- The interpreter resolves imports from the filesystem at parse time.
- In 0.2 the interpreter and the codegen share the same parser, analyzer, and evaluator.
- **Parity is mandatory in 0.2:** for every fixture, `Template::render` and the generated builder's `render` must produce byte-identical output for the same props. There is nothing to compare against in v0.1.

### 5.5 `mrk` interop

- `insular` re-exports `mrk` types and the `nodes!` macro.
- `fragment(nodes) -> Element` is a convenience for `mrk-pdf`: it returns `Element { name: "document", children: nodes, .. }`, matching `mrk-pdf`'s synthetic root convention.
- For a single-root component, users can take `nodes().remove(0)` and match on `Node::Element`.
- No framework adapters in v0.1.

### 5.6 Site API (`insular` crate)

```rust
pub struct Site { /* config + indexed files */ }

impl Site {
    pub fn load(root: &Path) -> Result<Self, SiteError>;
    pub fn config(&self) -> &SiteConfig;
    pub fn check(&self) -> Vec<Diagnostic>;
    pub fn build(&self, options: &BuildOptions) -> Result<BuildReport, SiteError>;
}

pub struct BuildOptions {
    pub out: Option<PathBuf>,   // overrides config `out`
    pub clean: bool,            // false = --no-clean
}

pub struct BuildReport {
    pub pages: usize,
    pub assets: usize,
    pub out: PathBuf,
}
```

`Diagnostic` is re-exported from `insular-core`; the site layer does not define a second one.

- The site model lives in `insular`, not the CLI, so a whole-site build is testable in-process without spawning a binary.
- `insular-cli` is a thin wrapper: argument parsing, exit codes, file watching, HTTP.
- `Site::load` reads `insular.json` and indexes files. `build` parses, analyzes, renders, writes.
- `check` returns diagnostics; `build` returns a report. The CLI owns all printing, so library tests assert on data.
- `Diagnostic` is the single diagnostic type shared by the interpreter, the site checker, and (in 0.2) the macro. It lives in `insular-core` and is re-exported here.

---

## 6. Architecture

### 6.1 Crate graph

```
insular-core (lib)            # v0.1: Value, JSON, expressions, analyzer, interpreter
├── mrk                       # data model: Node, Element, Renderable, escaping
└── mrk-html                  # HTML parser with spans; no third-party deps (`mrk` only); extracted from mrk-pdf

insular (lib)                 # v0.1: facade, re-exports, site model
├── insular-core
└── mrk

insular-cli (bin)             # v0.1: new/check/build/dev/gallery
├── insular                   # interpreter + site model
├── axum / tower-http
└── notify

insular-macros (proc-macro)   # 0.2 only
├── insular-core              # never `insular`: that would close a cycle
├── proc-macro2
└── quote
```

Why `insular-core` exists: a proc macro cannot depend on a crate that re-exports the macro. Keeping the analyzer, `Value`, and the interpreter in `insular-core` lets `insular-macros` depend on it while `insular` re-exports both. In 0.2, `insular` gains an optional `macros` feature (default on) that re-exports `components!`.

Dependency policy:

- `insular-core`, `insular`, and `mrk-html`: **zero third-party dependencies**. `mrk` and `mrk-html` are first-party siblings.
- `insular-macros`: `proc-macro2` + `quote` only. No `syn` (we generate Rust, we do not parse it).
- `insular-cli`: free to use libraries; these are not part of the published library contract.
- Dev-dependencies: prefer none; `trybuild` is allowed for compile-fail tests if hand-rolled checks become painful.
- No `unsafe` in `insular-core`, `insular`, `insular-macros`, or `mrk-html` (`#![forbid(unsafe_code)]`).

### 6.2 Pipeline

```
site files (pages/, layouts/, data/, static/)
   │
   ├─ mrk-html ─────────────────► spanned HTML AST
   │
   ├─ analyzer (insular-core) ──► imports resolved, tags classified, directives
   │                              validated, slots checked, scopes resolved,
   │                              islands marked, page props checked
   │
   ├─ interpreter (insular-core) ► Vec<mrk::Node> ─► String
   │                              (v0.1: build, dev, gallery, tests)
   │
   └─ codegen (insular-macros) ─► Rust source ─► Vec<mrk::Node> (0.2: apps)
```

Every path shares the parser and the analyzer. In v0.1 the interpreter is the only renderer; in 0.2 the codegen is added, and parity tests guarantee the two agree.

### 6.3 Codegen strategy (0.2)

Chosen: **compile-time codegen to Rust builders** (not "parse at compile time, interpret at runtime" for apps).

Implications to accept deliberately:

- Generated code is verbose; compile time grows with template size.
- Static markup becomes inlined builder calls; runtime rendering is fast.
- Directives become generated loops and `if`/`match` over `Value`.
- Every expression compiles to an evaluator call with a pre-parsed expression tree (or an inlined dispatch). Keep the evaluator small and monomorphic.
- If compile times become a problem, a future mode can embed the parsed template instead. Do not build it now.

Generated code must be deterministic (same input → same tokens) so it can be snapshot-tested.

### 6.4 Diagnostics

Compile time (0.2, `insular-macros`):

- The proc macro accumulates diagnostics instead of panicking.
- Each diagnostic carries: file path, line, column, message, and a source snippet.
- Emit a single `compile_error!` with a multi-line, rustc-style message at the macro call site:

```
error: insular: components/card.html:12:9: `:if` requires an expression
   |
12 |   <div :if="">
   |          ^^
```

- Stable Rust cannot point spans into external files; `file:line:col` in the message is the accepted trade-off. `insular check` provides the same diagnostics in CI with real exit codes.
- Every malformed fixture must produce a diagnostic, never a proc-macro panic. Test this with a catch-all corpus.

Site checking and building (v0.1):

- `Site::check` accumulates one `Diagnostic` per problem across every page, layout, and component. It never stops at the first error.
- The CLI prints diagnostics rustc-style with a source snippet and exits `1` when any exist.
- `build` runs the same analysis first and writes nothing when it produced errors; no partial site is left behind.
- A page-level error names the page. A component error names both the component and the importing page, following the import chain.

Runtime (interpreter):

- `Template::parse` returns `Result<_, TemplateError>` with spans.
- Rendering is lenient by design; missing values become `Null` (§4.5). Strict page-prop checking is a site-layer feature (`Site::check`), not a render mode.

### 6.5 File tracking and rebuilds (0.2)

- Every compiled file is referenced by `include_str!` in generated code.
- File edits trigger a rebuild.
- File additions/removals require `cargo:rerun-if-changed` in `build.rs`; document this in the README and scaffold it.
- Paths are resolved from `CARGO_MANIFEST_DIR`, not the process CWD.

### 6.6 `mrk-html` extraction

Create `/Users/thiagooliveira/Trabalho/Lib/mrk-html` as a new crate with no third-party dependencies, derived from `mrk-pdf/src/html.rs`, then migrate `mrk-pdf`. Its only dependency is the first-party `mrk` crate, used by the `to_mrk`/`parse` adapters so the conversion exists once and both `mrk-pdf` and `insular-core` reuse it.

Public API:

```rust
pub struct Span { pub start: usize, pub end: usize }   // byte offsets
pub struct SourceMap<'a> { /* line/column lookup */ }

pub struct Document { pub nodes: Vec<Node>, pub span: Span }

pub enum Node {
    Element(Element),
    Text(Text),
    Comment(Comment),
    Doctype(Doctype),
}

pub struct Element {
    pub name: String,
    pub attributes: Vec<Attribute>,
    pub children: Vec<Node>,
    pub span: Span,
    pub name_span: Span,
}

pub struct Attribute {
    pub name: String,
    pub value: Option<String>,     // entity-decoded
    pub span: Span,
    pub name_span: Span,
    pub value_span: Option<Span>,
}

pub fn parse_fragment(src: &str) -> Result<Vec<Node>, ParseError>;
pub fn parse_document(src: &str) -> Result<Document, ParseError>;
pub fn parse(src: &str) -> Result<mrk::Element, ParseError>;  // mrk-pdf compatibility: synthetic `document` root
pub fn to_mrk(node: &Node) -> mrk::Node;
pub fn escape(s: &str) -> String;
```

Behavior carried over from `mrk-pdf`:

- Void elements, raw-text elements (`script`, `style`), entity decoding.
- Tag names lowercased.
- Mismatched/unterminated markup is an error; unclosed tags at EOF are auto-closed.
- Comments preserved in the AST, dropped from `mrk` output.
- Attribute names may contain `:`, `@`, `-`, `_`, `.` (needed for directives).

New behavior:

- Byte spans on every node and attribute.
- Fragment vs document parsing.
- `<template>` treated as a normal element.
- Script content **preserved** in the AST (the current `mrk-pdf` parser drops it; `mrk-pdf` can keep dropping it at conversion time).

`mrk-pdf` migration:

- Replace `src/html.rs` with a thin adapter over `mrk-html`.
- Keep `take_style_blocks` and `find_body` as adapters on `mrk::Element`.
- All existing `mrk-pdf` tests (including the corpus) must pass unchanged.
- Delete the vendored tokenizer.

---

## 7. Static sites and CLI

Binary: `insular`. The site model is the v0.1 product; the CLI is its user interface. The work lives in `insular::Site` (§5.6) so it can be tested without spawning a process.

### 7.1 Directory layout

```
site/
├── insular.json          # config, optional (defaults apply)
├── pages/                # one .html per page, optional <stem>.json sidecar
│   ├── index.html
│   └── about.html
├── layouts/              # layouts/<name>.html
│   └── base.html
├── components/           # imported with relative paths
│   └── card.html
├── data/                 # data/<stem>.json is exposed as prop <stem>
│   └── nav.json
└── static/               # copied verbatim into out/
    └── style.css
```

- Only `pages/` is required. A directory containing `insular.json` **or** `pages/` is a site; `insular check` uses that to auto-detect.
- Where components live is a convention, not a rule. Imports are relative paths, so a component may sit anywhere. `components/` is what `insular new` scaffolds and what the docs use.
- Files under `pages/` other than `*.html` and `<stem>.json` are ignored. Dotfiles are always ignored.
- Symlinks are not followed, which keeps builds free of cycles.

### 7.2 `insular.json`

```json
{
  "site": {
    "title": "Example",
    "base_url": "https://example.com"
  },
  "out": "dist",
  "layout": "base",
  "url_style": "pretty",
  "prop_check": "strict"
}
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `site` | object | `{}` | Injected as the `site` prop on every page |
| `site.base_url` | string | `""` | Prefix for `page.url`; trailing slash trimmed |
| `out` | string | `"dist"` | Output directory, relative to the site root |
| `layout` | string or null | `null` | Default layout name for pages |
| `url_style` | `"pretty"` or `"file"` | `"pretty"` | Output path mapping (§7.6) |
| `prop_check` | `"strict"` or `"lenient"` | `"strict"` | Page prop validation (§7.7) |

- Every key is optional. A missing `insular.json` is equivalent to `{}`.
- Unknown **top-level** keys are an error, so typos surface at build time. Keys inside `site` are arbitrary data.
- String enums, not booleans: adding `url_style: "directory"` later is a variant, not a second flag.
- `out` must be relative, non-empty, free of `..`, and must not be the site root.
- `site` may hold any JSON. It is a prop, not a template.

### 7.3 Pages

- Every `.html` file under `pages/` is a page. Nested directories are allowed and map into the URL.
- `pages/about.html` may have `pages/about.json`: a JSON object whose keys are page props.
- A `*.json` under `pages/` with no matching `.html` is an error (catches typos and half-renames).
- A page is parsed in **page mode**: it may import components and use every directive and interpolation, but `<slot>` is an error because a page has no caller.
- A page may be a fragment or a full document. A full-document page cannot use a layout (§7.5).
- Props visible to a page, lowest precedence first:
  1. `site` from `insular.json`
  2. one prop per `data/<stem>.json`, keyed by stem
  3. keys from the page sidecar
  4. `page`, injected last and not overridable
- `page` is `{ "path": "pages/about.html", "url": "https://example.com/about/" }` when `base_url` is set, and `{ "path": "pages/about.html", "url": "/about/" }` otherwise.
- `page.path` is relative to the site root, always `/`-separated.
- `page.url` is `site.base_url` (trailing slash trimmed) joined with the page path. An empty `base_url` yields a root-relative URL such as `/about/`. A base of `https://example.com/blog` yields `https://example.com/blog/about/`.
- Reserved prop names: `site` and `page`. A data stem or sidecar key with either name is an error.
- A sidecar that is not a JSON object is an error.

### 7.4 Data

- `data/<stem>.json` is exposed as the prop `<stem>` on every page and layout.
- `<stem>` must be a valid expression identifier: `[A-Za-z_][A-Za-z0-9_]*`. `data/my-posts.json` is an error; rename it to `my_posts.json`.
- Data is loaded once per build and may contain any JSON.
- Data props are **not** visible to components. A component sees only what it is passed: `<list items="{{ posts }}">`.
- A data stem that collides with a sidecar key is resolved by the precedence in §7.3, not an error.

### 7.5 Layouts

- `layouts/<name>.html` is a layout. `<name>` is the file stem; nested directories are not supported.
- Selection: the page sidecar's `"layout"` key wins, then the config `layout`, then no layout.
- `layout` is a reserved sidecar key: it is consumed for layout selection and is **not** a page prop.
- `"layout": null` in a sidecar opts that page out of the config default. An absent key inherits the default.
- The layout renders with the page's merged props plus `page`, so shared data such as nav menus is available in both.
- Page content fills the layout's default slot. A top-level `<template slot="name">` in the page fills the layout's named slot `name`; everything else fills the default slot. This is the ordinary component-slot machinery, so layout slot fallbacks work too.
- Layouts are parsed in **layout mode**: slots are allowed and imports are relative to the layout file.
- A layout may be a full document, which is the common case.
- A missing layout is a build error naming both the page and the expected path.

### 7.6 URL mapping and output

`url_style: "pretty"` (default):

| Source | Output | URL |
|---|---|---|
| `pages/index.html` | `dist/index.html` | `/` |
| `pages/about.html` | `dist/about/index.html` | `/about/` |
| `pages/blog/post.html` | `dist/blog/post/index.html` | `/blog/post/` |
| `pages/404.html` | `dist/404.html` | `/404.html` |

`url_style: "file"`:

| Source | Output | URL |
|---|---|---|
| `pages/index.html` | `dist/index.html` | `/` |
| `pages/about.html` | `dist/about.html` | `/about.html` |
| `pages/blog/post.html` | `dist/blog/post.html` | `/blog/post.html` |
| `pages/404.html` | `dist/404.html` | `/404.html` |

- `404.html` keeps its filename in both styles so static hosts serve it as the not-found page.
- Two sources mapping to the same output file are a build error naming both, e.g. `pages/about.html` and `pages/about/index.html` under `"pretty"`.
- `static/**` is copied verbatim into `out/`, preserving structure. A static file colliding with a generated page is a build error naming both.
- Pages are written as UTF-8 exactly as rendered; no trailing newline is added.
- Traversal is sorted by path, so builds are reproducible.
- Every output path is validated to stay inside `out` before anything is written.

### 7.7 Prop checking

- `"strict"` (default): every prop root used by a page or its layout must exist in the merged bag. Each missing name produces one diagnostic naming the page and the expression's location.
- A key whose value is `null` counts as **supplied**. That is how optional props are expressed: put `"subtitle": null` in the sidecar, then `<h2 :if="subtitle">{{ subtitle }}</h2>`.
- `"lenient"`: missing props render as `Null` with no diagnostics, for drafting.
- Components invoked **inside** a page are always lenient. Strict checking covers page and layout expressions only; a component's props are runtime values.
- The check uses the analyzer's scopes, so `:each` bindings and slot-local names are never mistaken for page props.

### 7.8 Build cleanliness and safety

`insular build` cleans `out` by default. It **refuses to clean** (errors before touching any file) when:

- `out` resolves to the site root or to a parent of it;
- `out` resolves outside the site root;
- `out` contains a `.git` directory;
- `out` is the filesystem root or the user's home directory.

`--no-clean` skips removal and writes over existing files. `--out <dir>` overrides the config value and is subject to the same checks.

Analysis runs to completion before `out` is cleaned, so a template error leaves the previous site intact. A mid-build I/O failure can leave a partial tree; the next default build repairs it by cleaning.

### 7.9 Commands

```
insular new <dir>
insular check [dir]
insular build [dir] [--out <dir>] [--no-clean]
insular dev [dir] [--port 4000] [--open]
insular gallery [components-dir] [--port 4002] [--open]
insular component <subcommand>
```

Component subcommands:

```
insular component generate <name> [--dir <components-dir>] [--flat] [--no-js] [--no-css] [--island] [--ts]
insular component package [components-dir/<name>] [--bump [<version>]]
insular component add <url-or-path> [--dir <components-dir>] [--as <name>]
insular component clone <url-or-path> [--dir <components-dir>] [--as <name>]
insular component update <path> [--version <version>] [--force] [--yes] [--dry-run]
insular component update --all [--force] [--yes] [--dry-run]
insular component downgrade <path> --version <version> [--force] [--yes] [--dry-run]
```

- `dir` defaults to `.` for `check`, `build`, and `dev`.
- `component generate` defaults to `./components` if it exists, otherwise the current directory.
- `check`: a site when `insular.json` or `pages/` exists, otherwise a component tree. Exit `0` clean, `1` on diagnostics.
- `build`: requires a site. Exit `0` on success, `1` on error.
- `dev`: build, serve `out/` on the port, watch `pages/`, `layouts/`, `data/`, `components/`, `static/`, and `insular.json`; rebuild on change and reload the browser over SSE. A build error renders as an overlay while the last good page stays visible.
- `gallery`: the component gallery from §7.11. It does not need a site.
- `component package`: copies the current root files of a versioned component into `dist/v<version>/`, writes the version manifest with SHA-256 hashes, and updates the root `manifest.json` version. Run inside the component directory or pass the component path.
- `component add`: downloads a versioned component from a URL or local path into the local `components/` tree, verifies file hashes, and skips overwriting when hashes match. The URL may end with `/v<version>` to pin a version; otherwise the root manifest's default version is used.
- `component generate`: scaffolds a new directory component with `<name>.html`, `<name>.css`, `<name>.js`, `<name>.preview.json`, and `tests/default.test.json`. Use `--flat` for a flat component, `--no-js`/`--no-css` to skip those files, `--island` to generate a minimal island JS module, and `--ts` to emit TypeScript.

### 7.10 `insular new`

Scaffolds a minimal site:

```
insular.json
pages/index.html
pages/index.json
layouts/base.html
components/greeting.html
static/style.css
.gitignore          # dist/
README.md           # the three commands
```

- The generated site builds and serves with `insular build` and `insular dev`. No Rust code involved.
- No `build.rs` in v0.1; it arrives with the macro in 0.2.

### 7.11 `insular gallery`

- Component gallery: no site, no Rust build.
- Defaults to `./components` if it exists, otherwise the current directory.
- Serves an index of components grouped by directory, plus a detail page per component.
- Renders every preview variant: `<stem>.preview.json` is the default, and `<stem>.preview.<name>.json` renders additional named variants.
- Raw source view per component.
- Watches `.html` and `*.preview.json`; reloads via SSE.
- Shows diagnostics in the UI when a file fails to parse.
- Does **not** execute arbitrary Rust or application logic.

Preview file format:

```json
{
  "user": { "id": 7, "name": "Ada" },
  "items": ["a", "b"]
}
```

Preview props are parsed with `insular_core::json`, the same zero-dependency parser used for site data and islands. There is one JSON implementation in the project, and it lives in the core (§7.4).

#### Directory components

A component may be a single `.html` file or a directory with the same name:

```
components/
├── button.html                 # flat component
├── button.preview.json
├── card/
│   ├── card.html               # directory component
│   ├── card.css                # optional component styles
│   ├── card.js                 # optional island module
│   └── card.preview.json
```

Rules:

- A directory component is recognized when `<name>/<name>.html` exists.
- Flat `<name>.html` takes precedence if both exist.
- Preview props live next to the template: `<name>.preview.json` or `<name>/<name>.preview.json`.
- `<name>.css` (flat or inside the directory) is served by `insular gallery` and copied to `out/islands/<name>.css` during a site build.
- `<name>.js` (flat or inside the directory) is copied to `out/islands/<name>.js`; it is the user-written island module.

### 7.12 Island client assets

For components marked with `:island="<name>"`, the build emits client-side assets under `out/islands/`:

- `out/islands/<name>.view.js` — generated from the component HTML by the JS view codegen.
- `out/islands/<name>.js` — the user-written island module, if present.
- `out/islands/<name>.css` — the user-written component styles, if present.

Pages that use the island receive:

- `<link rel="stylesheet" href="/islands/<name>.css">` in the `<head>`, if the CSS exists.
- `<script type="module" src="/islands/<name>.js"></script>` before `</body>`, if the JS exists.
- A small bootstrap script that imports `@insular/runtime` and calls `mountAll()`.

The generated `view.js` is not checked into source; the HTML is the single source of truth for markup.

### 7.13 `insular component generate`

Scaffolds a new component with a working preview fixture and snapshot test.

Directory component (default):

```
components/<name>/
├── <name>.html
├── <name>.css
├── <name>.js
├── <name>.preview.json
└── tests/
    └── default.test.json
```

Flat component (`--flat`):

```
components/
├── <name>.html
├── <name>.css
├── <name>.js
├── <name>.preview.json
└── tests/
    └── <name>/
        └── default.test.json
```

Rules:

- `<name>` must not be empty, contain whitespace or path separators, start with `insular-`, or collide with a standard HTML element or reserved name (`slot`, `template`).
- `--no-js` skips the `.js` file; `--no-css` skips the `.css` file.
- `--island` creates a minimal island module (`export default { init: () => [{}, { tag: 'none' }] };`) and implies `--no-js` is not allowed.
- The command refuses to overwrite any existing file.
- The generated HTML uses a single `{{ message }}` prop; the preview and test fixtures supply it, so the component renders in the gallery and passes `insular test` after `--update`.

### 7.14 Pre-commit / CI recipe

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
insular check
insular build --out "$(mktemp -d)"
```

Encode this as `scripts/check.sh` and a pre-commit hook, per the styleguide rule that deterministic rules must be automated. Building to a temporary directory keeps CI from leaving `dist/` behind.

---

## 8. Testing strategy

### 8.1 Test layers

| Layer | What | How |
|---|---|---|
| Parser | `mrk-html` tokenization, entities, spans, errors | Table-driven unit tests + malformed corpus |
| Expressions | Lexing, precedence, truthiness, equality, paths, `??` | Table-driven: one table per operator family |
| Analyzer | Imports, tag classification, directive validation, slots, scopes, forwarding, page/layout/component modes | Fixture + expected error table |
| Interpreter | Rendered HTML for every directive/slot/forwarding/island case | Golden files (`assert_eq!` against `tests/golden/*.html`) |
| Site | Config parsing, page/data merge, layout slot filling, URL mapping, clean safety | In-process `Site::build` into a tempdir; assert the file tree and file bytes |
| Codegen (0.2) | Generated Rust compiles and renders identically to the interpreter | Integration fixtures + parity assertion |
| Diagnostics | Every malformed fixture yields one diagnostic, no panic | Corpus test (§8.4) |
| CLI | Exit codes, `new` scaffold, gallery routes, dev reload | Integration tests + a small scripted smoke test |

### 8.2 Golden files

- Input: `tests/fixtures/<case>/` with `components/*.html` and `props.json`.
- Expected: `tests/fixtures/<case>/expected.html`.
- One test body iterates the fixture table; adding a case adds a directory.
- No third-party snapshot crate required.

### 8.3 Parity test (0.2)

Deferred with the macro. Builders will expose a hidden constructor so the harness can inject a whole props/slots bag:

```rust
assert_eq!(
    Template::parse_file(&component)?.render(&props, &slots),
    generated_component::from_parts(props.clone(), slots.clone()).render(),
);
```

`from_parts` is `#[doc(hidden)]`; it is not part of the public builder API. Do not add it to v0.1, where there is no codegen to compare against.

Fixtures must cover: nested imports, multiple roots, full documents, all directives, nested `:each`, `:else-if` chains, named/default slots + fallbacks, forwarding merges, islands, escaping, missing values, and typeless coercion.

### 8.4 Analyzer failure corpus

Known-bad inputs (one per error class) live under `tests/fixtures/errors/<case>/` with the offending file and the expected diagnostic (`file:line:col` + message substring). The harness runs the analyzer and compares diagnostics exactly, including their count and order. In 0.2 the same corpus is reused for compile-fail tests of the macro, added with `trybuild` only if the hand-rolled harness becomes unwieldy.

### 8.5 Definition of done for v0.1 (static sites)

- [ ] The worked site in section 16 builds with `insular build` and produces exactly the expected tree and bytes.
- [ ] Every acceptance table in section 9 passes, including §9.8 (site behavior).
- [ ] Every malformed fixture yields one diagnostic with `file:line:col`; nothing panics on malformed input.
- [ ] `insular check` exits nonzero on errors and zero on a clean tree, for both a site and a component tree.
- [ ] `insular build` is reproducible: two consecutive builds produce byte-identical output.
- [ ] Cleaning is refused for every unsafe `out` in §7.8; `--no-clean` leaves existing files alone.
- [ ] A build that fails analysis writes nothing and leaves a previous good site intact; a mid-write I/O failure may leave a partial tree that the next clean build repairs.
- [ ] `insular dev` rebuilds on change and reloads over SSE; a template error shows an overlay without losing the last good page.
- [ ] `insular gallery` serves components, applies `*.preview.json`, renders named variants, and reloads on change.
- [ ] `insular new` scaffolds a site that builds and serves with no edits.
- [ ] `insular component generate` scaffolds a component that renders in the gallery and passes `insular test` after `--update`.
- [ ] `cargo doc --workspace --no-deps` passes with `-D warnings`.
- [ ] `insular-core`, `insular`, and `mrk-html` have zero third-party dependencies.
- [ ] `mrk-pdf` is migrated to `mrk-html` with its full test suite green.
- [ ] README, LICENSE-MIT, MSRV CI, and crates.io metadata are in place.
- [ ] The crates are published in order: `mrk-html`, `insular-core`, `insular`. `insular-cli` is not published.

---

## 9. Contract and acceptance criteria

Per the styleguide, every behavior below is written as executable acceptance criteria. Implementation order: write the failing test first, then the code.

**Reading the tables:** "compile error" means the analyzer rejects the input: `insular check`/`build` fails with a `file:line:col` diagnostic and no output is written. In 0.2 the same diagnostic is also surfaced by the macro. "Compiled" in the When column means the template was parsed and analyzed by either path.

### 9.1 Composition

| Given | When | Then |
|---|---|---|
| `card.html` imported as `<card>` | the file renders | the card's content appears in place of the tag |
| `card.html` not imported | `<card>` appears in the file | it renders literally as `<card></card>` |
| two imports with the same stem | the file is analyzed | a compile error names both import lines |
| `card.html` imports `avatar.html` | a third file imports only `card.html` | `<avatar>` is not available in the third file |
| `<link rel="stylesheet" href="x.css">` | the file renders | it renders literally as `<link rel="stylesheet" href="x.css">` |
| `<link rel="insular-import preload" href="./card.html">` | the file is analyzed | a compile error points at `rel` |
| `<link rel="insular-import" href="./card.html">…</link>` | the file is analyzed | a compile error: imports are void |
| an import sharing a line with content | the file is analyzed | a compile error points at that line |
| an import inside `<head>` of a full document | the file renders | `<card>` resolves and the import leaves no output |
| `<link rel="INSULAR-IMPORT" href="./card.html">` | the file is analyzed | it is treated as an import |

### 9.2 Slots

| Given | When | Then |
|---|---|---|
| a component with `<slot>` | the caller passes children | children render where the slot is |
| a component with `<slot name="footer">` | the caller passes `<template slot="footer">` | template children render at the named slot |
| a slot with fallback content | the caller passes nothing | fallback renders |
| a slot with fallback content | the caller passes content | fallback does not render |
| slot content references `{{ user.name }}` | the caller's `user` is set | the caller's value is used |
| a component with no `<slot>` | the caller passes children | compile error |

### 9.3 Directives

| Given | When | Then |
|---|---|---|
| `:each="item in items"` over 3 items | rendered | the element repeats 3 times |
| `:each="(item, i) in items"` | rendered | `i` is 0, 1, 2 |
| `:each` over a non-list | rendered | zero iterations |
| `:if="false"` | rendered | the element is absent |
| `:if` / `:else-if` / `:else` chain | the first condition is false and the second true | only the `:else-if` branch renders |
| `:else` without a preceding `:if` | analyzed | compile error |
| `{{ user.name }}` in text | `user.name` is `<b>` | output is `&lt;b&gt;` |
| `:html="fragment"` | `fragment` is `<b>x</b>` | output is `<b>x</b>` |
| `:html` with child nodes | analyzed | compile error |
| unknown `:nope` attribute | analyzed | compile error |

### 9.4 Props and forwarding

| Given | When | Then |
|---|---|---|
| `<card title="Hi">` | rendered | `title` is the string `"Hi"` |
| `<card disabled>` | rendered | `disabled` is `true` |
| `<card user="{{ user }}">` | `user` is a map | the map is passed, not a string |
| `<card id="caller" class="extra">` | the component root has `id="card" class="base"` | output is `id="caller"` and `class="base extra"` |
| `<card data-x="1">` | the component root has `data-x="0"` | output is `data-x="1"` |
| a prop set twice under kebab and snake names | analyzed | compile error |
| a missing prop | rendered | `Null`; no panic |

### 9.5 Escaping

| Given | When | Then |
|---|---|---|
| text interpolation of `a < b & c` | rendered | `a &lt; b &amp; c` |
| attribute interpolation of `"quoted"` | rendered | `&quot;quoted&quot;` |
| `:html` of `<b>x</b>` | rendered | raw `<b>x</b>` |
| a `Null` attribute value | rendered | the attribute is omitted |
| a `false` boolean attribute | rendered | the attribute is omitted |
| a `true` boolean attribute | rendered | the attribute is bare |

### 9.6 Islands

| Given | When | Then |
|---|---|---|
| `<card :island="user-card" user="{{ user }}">` | rendered | each root has `data-insular-island="user-card"` |
| the same | rendered | `data-insular-props` decodes to `{"user":{…}}` |
| `:island` on a literal `<div>` | analyzed | compile error |
| a component with two roots and `:island` | rendered | both roots carry the attributes |

### 9.7 Diagnostics

| Given | When | Then |
|---|---|---|
| an unclosed `<div>` | compiled | one diagnostic with `file:line:col` |
| a missing import target | compiled | one diagnostic at the import line |
| a malformed directive expression | compiled | one diagnostic pointing at the attribute |
| any malformed fixture | compiled | no panic (in 0.2, no proc-macro panic) |

### 9.8 Site behavior

| Given | When | Then |
|---|---|---|
| `pages/about.html`, sidecar `{"title": "About"}` | built | `title` is `"About"` |
| `data/nav.json`, sidecar with key `nav` | built | the sidecar value wins |
| `site` in `insular.json`, a sidecar with key `site` | loaded | an error: reserved prop name |
| a data file whose stem is not an identifier (`my-posts.json`) | loaded | an error naming the file |
| a sidecar for a nonexistent page | loaded | an error naming the orphan |
| a sidecar whose JSON is not an object | loaded | an error |
| `prop_check: "strict"`, page uses `{{ missing }}` | checked | one diagnostic naming the page and location |
| same, sidecar has `"missing": null` | checked | no diagnostic; renders empty |
| `prop_check: "lenient"`, page uses `{{ missing }}` | checked | no diagnostic; renders empty |
| `:each` binding used in a page expression | checked | never reported as a missing page prop |
| component invoked in a page with an unknown prop | checked | no diagnostic (components are lenient) |
| `insular.json` with an unknown key | loaded | an error naming the key |
| `out` set to `.` or `..` or an absolute path outside the root | built | refuses before deleting anything |
| `out` containing `.git` | built | refuses before deleting anything |
| `layout: "base"` in config, page sidecar without `layout` | built | page renders through `base` |
| page sidecar `"layout": null`, config has `layout: "base"` | built | page renders with no layout |
| page sidecar `"layout": "wide"` | built | `layouts/wide.html` is used |
| config names a missing layout | built | an error naming the page and the expected path |
| page is a full document and config sets a layout | built | an error: full documents cannot use a layout |
| page contains `<slot>` | checked | an error: pages have no caller |
| page has a top-level `<template slot="aside">` | built | it fills the layout's `aside` slot; the rest fills the default slot |
| layout with a slot fallback, page passes nothing | built | fallback renders |
| `url_style: "pretty"`, `pages/about.html` | built | `dist/about/index.html` |
| `url_style: "file"`, `pages/about.html` | built | `dist/about.html` |
| `pages/404.html` in either style | built | `dist/404.html`, URL `/404.html` |
| `pages/about.html` and `pages/about/index.html`, pretty | built | an error naming both sources |
| `static/style.css` | built | `dist/style.css` is byte-identical |
| a static file and a page map to the same output | built | an error naming both |
| `site.base_url = "https://example.com/blog"` | built | `page.url` is `https://example.com/blog/about/` for `pages/about.html` |
| no `site.base_url`, `pages/about.html` | built | `page.url` is `/about/` |
| any site | built twice | the two output trees are byte-identical |
| a page with a template error | built | the build fails; nothing is written; previous `out` intact |
| `insular build --no-clean` on a dirty `out` | built | writes over files, deletes nothing |
| `insular new demo` | the scaffold is built | `dist/index.html` exists; no Rust involved |
| `insular check` on a clean site | run | exit 0 |
| `insular check` on a site with one bad page | run | exit 1, one diagnostic |

### 9.9 JS companion runtime (M8.1)

| Given | When | Then |
|---|---|---|
| an island module with `init`/`update`/`view` | mounted on a `[data-insular-island]` root | the initial view is rendered inside the root |
| the island's view has a button with `onclick: () => send(msg)` | the button is clicked | `update` receives the message and the view re-renders |
| `update` returns an `IslandEvent.task` | the task resolves | the task can call `send` with a follow-up message |
| `update` returns an `IslandEvent.emit(name, detail)` | the event runs | a `CustomEvent` with `name` and `detail` is dispatched from the island root |
| the island exports `listen` with `Listen.on('click', ...)` | the island mounts | the listener is attached and sends messages on matching events |
| two island roots exist on the same page | the runtime mounts all | each island has its own model and update loop |

### 9.12 Directory components (T3.8)

| Given | When | Then |
|---|---|---|
| `components/button/button.html` exists | `insular gallery` indexes components | `button` appears and renders using `button/button.preview.json` |
| `components/button/button.html` and `components/button/button.css` exist | the gallery previews `button` | the preview page loads `button.css` |
| `components/button.html` and `components/button/button.html` both exist | `insular check` runs | only the flat `button.html` is checked (flat wins) |
| `components/card/card.html` has a parse error | `insular check` runs | the diagnostic points to `card/card.html` |

### 9.13 Island asset pipeline (M8.4)

| Given | When | Then |
|---|---|---|
| a page uses `<cart :island="cart">` and `components/cart/cart.{html,js,css}` exist | `insular build` runs | `out/islands/cart.{view.js,js,css}` exist and the page links to the CSS and JS |
| a page uses `<card :island="user-card">` and `components/card.{html,js,css}` exist | `insular build` runs | `out/islands/user-card.{view.js,js,css}` are emitted from the `card` component |
| a page uses a non-island component | `insular build` runs | no `out/islands/` files are created for that component |
| a page uses any island | `insular build` runs | `out/islands/` contains the embedded runtime modules (`runtime.js`, `vdom.js`, `expr.js`, `diffpatch.js`, `island.js`) |
| an island template contains unsupported JS codegen features | `insular build` runs | the build reports a diagnostic and writes nothing |

### 9.14 Component snapshot testing (T3.9)

| Given | When | Then |
|---|---|---|
| `components/button/tests/default.test.json` exists with `props` | `insular test` runs | the component renders and compares to `default.snapshot.html` |
| `components/button/tests/primary.test.json` exists with `props` and `"js": true` | `insular test` runs | both `primary.snapshot.html` and `primary.snapshot.js` are checked |
| `components/dropdown/tests/default.test.json` exists and the template uses `@click` | `insular test` runs | `default.snapshot.html` is checked and `default.snapshot.salt.js` is generated and compared |
| `components/card.tests/default.test.json` sets `"js": false` | `insular test --update` runs | only the HTML snapshot is generated; JS codegen errors are ignored |
| a snapshot exists but the rendered output differs | `insular test` runs | a diagnostic shows the file path and a line-by-line diff |
| a snapshot is missing | `insular test` runs | the snapshot is created from current output and reported as created; the run succeeds |
| snapshots are missing or stale | `insular test --update` runs | the snapshots are regenerated from current output |

### 9.10 JS view codegen (M8.2)

| Given | When | Then |
|---|---|---|
| a component HTML file with a single root element, no directives, no interpolation, no child components, and no slots | the static-shell generator runs | it emits a `view(model, send)` module importing `@insular/runtime` |
| the generated view is mounted on a server-rendered `[data-insular-island]` root | the initial model matches the server props | the hydrated DOM is byte-identical to the server render (no patches applied) |
| a component contains directives, interpolation, child components, slots, fragments, or multiple roots | the static-shell generator sees it | it reports an unsupported-feature error instead of emitting incorrect JS |

### 9.11 JS directive-aware codegen (M8.3)

| Given | When | Then |
|---|---|---|
| a component uses `{{ expr }}` in text or attributes | the generator runs | the emitted JS evaluates the expression with `get(model, ...)` and escapes the result |
| a component uses `:html="expr"` | the generator runs | the emitted JS emits `raw(get(model, ...))` |
| a component uses `:if="expr"`, `:else-if="expr"`, `:else` chains | the generator runs | the emitted JS uses `truthy(get(model, ...))` ternary chains |
| a component uses `:each="item in expr"` | the generator runs | the emitted JS maps over the list and scopes the binding |
| the generated view is mounted on a server-rendered `[data-insular-island]` root | the model matches the server props | the hydrated DOM matches the server-rendered bytes for every directive fixture |

### 9.15 Versioned components and `insular component add` / `insular component package`

| Given | When | Then |
|---|---|---|
| `components/button/manifest.json` exists with `version: "1.0.0"` and `components/button/button.html` exists | `<link rel="insular-import" href="./button">` is analyzed | tag `<button>` resolves to the root `button.html` |
| `components/button/manifest.json` exists with `version: "1.0.0"` and no root `button.html`, but `dist/v1.0.0/button.html` exists | `<link rel="insular-import" href="./button">` is analyzed | tag `<button>` resolves to `dist/v1.0.0/button.html` |
| `components/button/manifest.json` exists with `version: "1.0.0"` and `dist/v1.0.0/` and `dist/v2.0.0/` exist | `<button :version="2.0.0">` is rendered | resolves to `dist/v2.0.0/button.html` |
| `<button :version="2.0.0">` but `dist/v2.0.0/button.html` is missing | analyzed | compile error naming the missing version |
| `<div :version="1.0.0">` | analyzed | compile error: `:version` only applies to versioned components |
| `<button :version="2.0.0">` but `components/button` is not versioned (no manifest) | analyzed | compile error |
| `insular component package` runs inside `components/button/` with root `button.html` and `manifest.json` `version: "1.0.0"` | command completes | `dist/v1.0.0/button.html` exists and `dist/v1.0.0/manifest.json` contains SHA-256 hashes matching the files |
| `insular component add https://example.com/components/button` runs | command completes | local `components/button/manifest.json` and `components/button/dist/v<default>/*` are created, hashes verified |
| `insular component add https://example.com/components/button/v2.0.0` runs | command completes | `components/button/dist/v2.0.0/*` are created and root manifest version is updated to `2.0.0` |
| `insular component add` downloads a version whose local hash already matches | command completes | files are not overwritten; reported as already present |
| `insular component add` downloads a version whose local hash differs for the same version | command runs | error: version collision / hash mismatch |

### 9.16 Component scaffolding (`insular component generate`)

| Given | When | Then |
|---|---|---|
| `insular component generate my-card` runs in a project with `components/` | command completes | `components/my-card/my-card.html`, `.css`, `.js`, `.preview.json`, and `tests/default.test.json` exist |
| `insular component generate my-card --flat` runs | command completes | `components/my-card.html`, `.css`, `.js`, `.preview.json`, and `components/tests/my-card/default.test.json` exist |
| `insular component generate my-card --no-css --no-js` runs | command completes | only `my-card.html`, `.preview.json`, and the test fixture are created |
| `insular component generate my-card --island` runs | command completes | `my-card.js` contains a minimal island `init` export |
| `insular component generate button` runs | command runs | error: `button` collides with a standard HTML element |
| any generated file already exists | command runs | error naming the existing file; nothing is overwritten |
| a generated directory component is built or previewed | `insular test --update` then `insular test` runs | the default fixture snapshot passes |

### 9.17 Design-system theming (M10)

| Given | When | Then |
|---|---|---|
| `insular.json` contains `theme: ["themes/acme.css"]` | `insular build` runs | every rendered page links `/themes/acme.css` in `<head>` before `</head>` |
| `insular.json` contains `theme: ["themes/primitives.css", "themes/acme.css"]` | `insular build` runs | both files are linked in the order declared |
| a component CSS rule uses `var(--button-bg, var(--color-action-primary))` | the site theme defines `--color-action-primary` but not `--button-bg` | the rendered component uses the `--color-action-primary` fallback value |
| a component CSS rule uses `var(--button-bg)` | the site theme defines `--button-bg: #f90` | the rendered component uses `#f90` |
| the gallery serves components and `themes/` contains two or more CSS files | the user selects a theme from the gallery toolbar | the preview reloads with `data-theme` set to the selected file stem |
| a theme file is edited while `insular dev` is running | the watcher detects the change | the browser reloads |

### 9.18 Nested component directories and aliasing (M11)

| Given | When | Then |
|---|---|---|
| `components/about/team.html` exists | a page imports it with `<link rel="insular-import" href="../components/about/team.html" as="about-team">` | tag `<about-team>` renders the component |
| `insular.json` contains `aliases: {"shadcn-button": "components/shadcn/button"}` | a page imports `<link rel="insular-import" href="shadcn-button">` | tag `<shadcn-button>` resolves to `components/shadcn/button` and renders |
| `insular.json` contains `aliases: {"button": "components/shadcn/button"}` | `insular check` runs | error: alias key `button` collides with a standard HTML element |
| two imports resolve to the same tag without `as` | `insular check` or `insular build` runs | error naming the duplicate tag and the conflicting imports |
| `components/about/team.css` exists and the component is used on a page | `insular build` runs | CSS is emitted to `out/components/about/team.css` and linked as `/components/about/team.css` |
| `components/about/team.html` and `components/home/team.html` both exist, imported as `as="about-team"` and `as="home-team"` | `insular build` runs | both render and their CSS files do not collide |
| an alias key shadows an existing file path | `insular build` runs | alias wins; a warning is emitted |

### 9.19 Component lifecycle `--as` flags

| Given | When | Then |
|---|---|---|
| `insular component add <url> --as shadcn-button` | the component manifest name is `button` | installed into `components/shadcn-button/`; lock entry is `shadcn-button@<version>`; manifest still names `button` |
| `insular component add <url> --as shadcn-button` and `components/shadcn-button/manifest.json` already exists as a local component | `insular component add` runs | error: local name collision |
| `insular component clone <url> --as shadcn-button` | the component source name is `button` | cloned into `components/shadcn-button/` with files renamed to `shadcn-button.{html,css,js/ts}` |
| `insular component add <url> --as button` | `button` is a standard HTML element | error: invalid `--as` name |

### 9.20 Component update and downgrade

| Given | When | Then |
|---|---|---|
| `insular component add https://example.com/components/button` installed `button@1.0.0` and the remote default version is now `2.0.0` | `insular component update button` runs | `button` is updated to `2.0.0`; lock and root manifest are updated; dependents' graph edges point to `button@2.0.0` |
| `button@1.0.0` is installed and `https://example.com/components/button/v2.0.0` exists | `insular component update button --version 2.0.0` runs | `button` is updated to `2.0.0` |
| `button@1.0.0` is installed and the remote default version is still `1.0.0` | `insular component update button` runs | reported as already up to date; nothing is written |
| `button@2.0.0` is installed | `insular component downgrade button --version 1.0.0` runs | `button` is downgraded to `1.0.0` |
| `button@1.0.0` is installed | `insular component downgrade button --version 1.0.0` runs | error: target is not lower than current |
| `button@1.0.0` is installed | `insular component downgrade button --version 2.0.0` runs | error: target is not lower than current |
| `button@1.0.0` is installed and local files in `dist/v1.0.0/` differ from the lock hash | `insular component update button --version 2.0.0` runs | error: local modifications detected |
| `button@1.0.0` is installed, `dist/v2.0.0/` already exists with a different hash than the remote | `insular component update button --version 2.0.0` runs | error: version collision / hash mismatch |
| the scenario above | `insular component update button --version 2.0.0 --force` runs | the local `dist/v2.0.0/` is overwritten |
| `button@1.0.0` and `card@1.0.0` (which depends on button) are installed, both have newer default versions | `insular component update --all` runs | both are updated; the plan is displayed and confirmed before any write |
| `insular component update button` runs in interactive text mode | the plan is shown | a `[y/N]` prompt is presented; answering `n` aborts with no changes |
| `insular component update button --dry-run` runs | the plan would update | no files are written and the intended change is printed |
| `insular component update button` runs in JSON mode without `--yes` | — | error: JSON mode requires `--yes` or `--dry-run` |

### 9.21 Dynamic routes (T15.1)

| Given | When | Then |
|---|---|---|
| `pages/blog/[slug].html` and `pages/blog/[slug].json` with `[{ "params": { "slug": "hello" }, "props": { "title": "Hello" } }]` | `insular build` runs | `dist/blog/hello/index.html` exists and receives `slug` and `title` as props |
| `pages/blog/[slug].html` exists without `pages/blog/[slug].json` | `insular check` runs | error: missing sidecar for dynamic route |
| `pages/blog/[slug].json` contains an entry missing `params.slug` | `insular check` runs | error naming the missing parameter |
| `pages/blog/[slug].json` contains duplicate `params.slug` values | `insular check` runs | error naming the duplicate value |
| `pages/blog/[slug].html` and `pages/blog/about.html` both exist | `insular build` runs | error: dynamic route collides with static page |
| `params.slug` contains `/` or `..` | `insular check` runs | error: invalid slug value |
| `pages/blog/[slug].json` has `props.cover = "/img/cover.png"` and the template uses `<img src="{{ static(cover) }}">` | `insular build` runs | the rendered `src` points to the hashed static URL |

### 9.22 Sitemap and robots (T15.3)

| Given | When | Then |
|---|---|---|
| `site.url` is `"https://example.com"` and the site has `pages/about.html` | `insular build` runs | `dist/sitemap.xml` contains `https://example.com/about/` |
| `site.sitemap.exclude` is `["/drafts/*"]` and `pages/drafts/secret.html` exists | `insular build` runs | `/drafts/secret/` is absent from `sitemap.xml` and `Disallow: /drafts/` is in `dist/robots.txt` |
| `site.url` is missing | `insular build` runs | sitemap and robots are skipped; a warning is reported |
| the site is built twice | `insular build` runs twice | both `sitemap.xml` files are byte-identical |

### 9.23 Content-hashed static assets (T15.4)

| Given | When | Then |
|---|---|---|
| `static/img/logo.png` exists and a page has `<img src="/static/img/logo.png">` | `insular build` runs | `dist/static/img/logo.<hash>.png` exists and the rendered `<img>` points to it |
| `components/card/card.css` contains `url(/static/img/logo.png)` | `insular build` runs | the emitted CSS points to `logo.<hash>.png` |
| `components/card/card.js` contains a string literal `"/static/img/logo.png"` | `insular build` runs | the emitted JS points to `logo.<hash>.png` |
| the same `static/` tree is built twice | `insular build` runs twice | hashes and `dist/assets.json` are byte-identical |
| a page has `<img src="{{ static('img/logo.png') }}">` | `insular build` runs | the rendered `src` points to the hashed static URL |
| `static/projects/2026/cover/hero.jpg` exists | `insular build` runs | `dist/static/projects/2026/cover/hero.<hash>.jpg` exists |
| `components/button.css` exists and a page has `<link href="{{ components('button.css') }}">` | `insular build` runs | the rendered `href` points to `/components/button.<hash>.css` |
| `components/shadcn/button/button.css` exists and a page has `<link href="{{ components('shadcn/button/button.css') }}">` | `insular build` runs | the rendered `href` points to `/components/shadcn/button/button.<hash>.css` |
| a page has `<a href="{{ root('/about') }}">` | `insular build` runs | the rendered `href` is `/about/` (pretty URL) or `/about.html` (file URL) |
| a page uses `{{ static('img/missing.png') }}` | `insular check` runs | error naming the missing file and the referencing page |
| a page uses `{{ components('missing.css') }}` | `insular check` runs | error naming the missing component asset and the referencing page |

### 9.24 Data collections (T15.2)

| Given | When | Then |
|---|---|---|
| `collections/blog/hello-world.json` exists with `{ "title": "Hello" }` | a template uses `{{ collections.blog[0].title }}` | it renders `Hello` |
| `collections/blog/a.json` and `collections/blog/b.json` exist | a template iterates `collections.blog` | records appear sorted by filename: `a`, then `b` |
| `collections/blog/post.json` is a top-level array | `insular check` runs | error: collection record must be an object |
| `data/nav.json` and `collections/nav/` both exist | `insular build` runs | both `data.nav` and `collections.nav` are available independently |

### 9.25 Markdown content pages (M16)

| Given | When | Then |
|---|---|---|
| `content/blog/hello.md` exists with frontmatter `title: Hello` and markdown body | `insular build` runs | `dist/blog/hello/index.html` exists; `page.title` is `"Hello"`; `page.content` is the rendered HTML body |
| `content/blog/hello.md` exists without frontmatter | `insular build` runs | `page.content` is the rendered HTML; all other props are `Null` |
| `content/blog/hello.md` has frontmatter `layout: post` | `insular build` runs | `layouts/post.html` wraps the page; `page.content` fills a slot or `:html` binding |
| `content/blog/hello.md` has no `layout` and `insular.json` sets `layout: base` | `insular build` runs | `layouts/base.html` wraps the page |
| `content/blog/hello.md` has frontmatter `layout: null` and config sets `layout: base` | `insular build` runs | page renders with no layout |
| `content/blog/hello.md` has a sidecar `content/blog/hello.json` with `author: Ada` | `insular build` runs | `page.author` is `"Ada"`; sidecar values override frontmatter values with the same key |
| `content/blog/hello.md` references `![Alt](static('img/hero.jpg'))` | `insular build` runs | the image `src` is rewritten to the hashed static URL |
| `content/blog/hello.md` references `![Alt](img/hero.jpg)` and `static/img/hero.jpg` exists | `insular build` runs | the image `src` is rewritten to the hashed static URL |
| `content/blog/hello.md` references `![Alt](img/missing.jpg)` | `insular check` runs | error naming the missing file and the markdown source |
| `insular.json` sets `markdown_output: true` and `content/blog/hello.md` exists | `insular build` runs | `dist/blog/hello/index.html` exists and `dist/blog/hello/index.md` exists with the original markdown body |
| `insular.json` sets `markdown_output: true` and `pages/about.html` exists | `insular build` runs | `dist/about/index.html` exists and `dist/about/index.md` exists with a best-effort markdown rendering of the page body |
| `content/blog/` contains two or more `.md` files | a template iterates `collections.blog` | records appear sorted by filename, each record contains frontmatter fields plus `url`, `path`, and `content` |
| `content/blog/hello.md` has malformed YAML frontmatter | `insular check` runs | error with `file:line:col` pointing at the frontmatter |
| `content/blog/hello.md` has a top-level HTML block | `insular build` runs | the HTML is preserved in `page.content`; it is not escaped |

---

## 10. Milestones and tickets

Each ticket is a checkpoint. Do not start the next milestone until the previous one's acceptance tests pass.

### M0 — Shared parser

Status: **done** (2026-11-04). `mrk-html` 0.1.0 lives at `../mrk-html` with 45 integration tests, 10 unit tests, and 1 doctest; `mrk-pdf` is a thin adapter and its corpus goldens are unchanged.

| Ticket | Work | Acceptance |
|---|---|---|
| T0.1 | Create `mrk-html` from `mrk-pdf/src/html.rs`; add spans, fragment/document parsing, comment/doctype nodes, preserved script content, directive-friendly attribute names | Ported parser tests pass; span table tests pass; no third-party deps (`mrk` only); `#![forbid(unsafe_code)]` |
| T0.2 | Migrate `mrk-pdf` to `mrk-html`; delete the vendored tokenizer | `cargo test -p mrk-pdf --all-features` and `--no-default-features` pass; corpus golden output unchanged |

### M1 — Core model and interpreter

| Ticket | Work | Acceptance |
|---|---|---|
| T1.1 | Convert the repo to a workspace with `crates/insular-core`, `crates/insular`, `crates/insular-cli`; add LICENSE-MIT, README, rust-toolchain, CI | `cargo test --workspace` runs; clippy/fmt clean; `insular-core` and `insular` have zero third-party deps | Done |
| T1.2 | `Value`, `Props`, `Slots`, `Diagnostic`, `TemplateError`, conversions (`TryFrom<u64>/<usize>`, no `From<usize>`), `value!`, zero-dep JSON encode/decode | Table-driven conversion and JSON tests pass, including JSON round-trips and `u64` overflow | Done |
| T1.3 | Expression lexer/parser/evaluator | Table per operator family; precedence, truthiness, equality, paths, `??`, malformed inputs | Done |
| T1.4 | Template analyzer: imports (`<link rel="insular-import">`), tag classification, directives, slots, scopes, forwarding, islands, reserved names | Analyzer fixture table passes; every error class in §9.1–§9.7 has a test | Done |
| T1.5 | Interpreter renderer producing `Vec<mrk::Node>` + `String` | Golden fixtures pass for every directive and composition case; whitespace matches the source | Done |
| T1.6 | `Template` public API (`parse`, `parse_file`, `nodes`, `render`, `props`) and `TemplateError` | §5.4 API compiles; parse-time import resolution and `origin` handling tested | Done |

### M2 — Site model (`insular::Site`)

Status: **done** (2026-11-04).

| Ticket | Work | Acceptance |
|---|---|---|
| T2.1 | `insular.json` parsing: defaults, unknown-key errors, `out` validation, enum fields | §7.2 table passes; every invalid config has a test | Done |
| T2.2 | Site indexing: pages, sidecars, `data/`, layouts, `static/`; dotfile and symlink rules; orphan sidecars | §7.1 and §7.3 acceptance rows pass | Done |
| T2.3 | Prop merge and checking: `site` < data < sidecar < `page`; reserved names; strict/lenient | §7.3, §7.4, §7.7 and the strict-mode rows in §9.8 pass | Done |
| T2.4 | Layout selection and rendering, including sidecar override, full-document rejection, named-slot filling | §7.5 and the layout rows in §9.8 pass | Done |
| T2.5 | URL mapping (pretty/file), `404.html` special case, output collisions, static copy | §7.6 and the mapping rows in §9.8 pass | Done |
| T2.6 | `Site::check`, `Site::build`, clean safety, analysis-before-write, reproducible sorted traversal | §7.8 and §9.8 pass; two builds byte-identical; a failed analysis writes nothing | Done |

### M3 — CLI

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T3.1 | `insular check [dir]`: site vs component-tree auto-detect, rustc-style diagnostics, exit codes | §9.8 check rows pass; CLI integration tests | Done |
| T3.2 | `insular build [dir] [--out] [--no-clean]` | Builds `examples/site`; tempdir tests; exit codes | Done |
| T3.3 | `insular new <dir>` site scaffold | Scaffold builds with no edits | Done |
| T3.4 | `insular dev`: build + serve + watch + SSE reload + error overlay | Editing a page rebuilds and reloads; error overlay keeps the last good page | Done |
| T3.5 | `insular gallery [components-dir]`: gallery, raw source, `*.preview.json`, named variants, SSE | Routes and preview-prop tests pass | Done |
| T3.6 | `scripts/check.sh`, pre-commit hook, CI | The script passes on a clean tree and fails on a broken one | Done |
| T3.7 | `insular gallery [components-dir]`: enhanced gallery, variants, grouped index, SSE | Unit tests and `examples/gallery` render correctly | Done |
| T3.8 | Directory components: `components/<name>/<name>.html` layout, CSS served by gallery, `insular check` walks directory components | Flat and directory components both render in gallery; CSS appears in preview; check covers directory templates | Done |
| T3.9 | Component snapshot testing: `insular test [components-dir]` renders fixtures through the interpreter and JS view codegen, compares to `.snapshot.{html,js}` files, supports `--update` | Every fixture in `examples/gallery` passes; missing/mismatching snapshots report `file:line:col`-style diagnostics; `--update` regenerates baselines | Done |

### M4 — Docs and release

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T4.1 | README with the worked site and the five commands | Reader can go from zero to `insular dev` | Done |
| T4.2 | `examples/site` checked into the repo | Builds to the expected tree; used by integration tests | Done |
| T4.3 | Rustdoc, doctests, `#![deny(missing_docs)]` across all crates | `cargo doc --workspace --no-deps` with `-D warnings` | Done |
| T4.4 | Publish `mrk-html` 0.1.0, then `insular-core`, then `insular`; `insular-cli` stays unpublished; MSRV CI | `cargo publish --dry-run` clean for each published crate; MSRV job green | Paused |

### 0.2 roadmap

| Milestone | Scope | Status |
|---|---|---|
| M5 — Codegen | `insular-macros` crate, `components!` macro, builder types, inferred setters, slots, forwarding, `include_str!` tracking | Done |
| M6 — Parity | `from_parts` harness, interpreter/codegen parity across every fixture, `examples/app` | Done |
| M7 — Release | `insular` 0.2 with optional `macros` feature; publish `insular-macros` | Not started |
| M8.1 — JS runtime | `@insular/runtime` package: mount, update, view, events, tasks, listeners | Done |
| M8.2 — Static-shell view codegen | Rust codegen that emits a static `view(model, send)` ESM module from a component template | Done |
| M8.3 — Directive-aware view codegen | `:if`, `:else-if`/`:else`, `:each`, `:html`, `{{ }}` in generated views | Done |
| M8.4 — Island asset pipeline | Build emits `out/islands/<name>.{view.js,js,css}` and injects `<link>`/`<script>` tags for pages that use `:island="<name>"` | Done |
| M8.5 — Salt interactivity layer | Lightweight client-only interactivity (`@event` bindings, tree-shaken `out/salt.js`, size budget, build snapshots) | Done |
| M10 — Design-system theming | CSS-variable token convention, `theme` config, gallery theme switcher, white-label component workflow | Done |
| M11 — Nested component directories and aliasing | `alias` attribute, `aliases` map in `insular.json`, path-preserving asset output, tag collision detection | Done |
| M12 — Deterministic CLI surface | `--json` output, `--dry-run`, `insular status`, `--verify` for tests, consistent directory defaults | Done |
| M13 — Developer experience | SSE live reload in `insular dev`; `insular health` project diagnostic command | Done |

### M9 — CLI improvements

Status: **done**.

| Ticket | Work | Acceptance |
|---|---|---|
| [x] T9.1 | `insular component clone <url-or-path> [--dir <components-dir>]` — vendor a component and keep its TypeScript source (if any) instead of the compiled JavaScript | Cloned component is writable; `.ts` siblings are preserved when the source ships them; no hash verification; no lock-file entry; fails if `components/<name>/` already exists |
| [x] T9.2 | `insular test` polish — fixture discovery, snapshot auto-creation, diagnostics, and `--update` behavior documented and hardened | §9.14 acceptance rows pass; missing snapshots are created on first run; stale snapshots show a line-by-line diff |

### M10 — Design-system theming

Status: **done** (2026-11-07).

| Ticket | Work | Acceptance |
|---|---|---|
| [x] T10.1 | `theme` field in `insular.json` — array of CSS file paths that are auto-linked into every page | §9.17 theme-linking rows pass; missing files produce a diagnostic | Done |
| [x] T10.2 | Component token convention — `insular component generate` emits CSS that references `var(--<component>-<property>, var(--<semantic>-<token>))` fallbacks | Generated components render correctly with and without site theme overrides | Done |
| [x] T10.3 | Gallery theme switcher — discover CSS files in `themes/` and add a toolbar that sets `data-theme`/`data-brand` and reloads the preview | §9.17 gallery theme rows pass | Done |
| [x] T10.4 | Document white-labeling workflow: site theme files, component token conventions, and sharing components across brands | README section exists and the worked example uses CSS variables | Done |

### M11 — Nested component directories and aliasing

Status: **done**.

| Ticket | Work | Acceptance |
|---|---|---|
| [x] T11.1 | Path-preserving asset output for nested flat and directory components | §9.18 asset rows pass; no output collisions for same-named components in different directories |
| [x] T11.2 | `as` attribute on `<link rel="insular-import">` | §9.18 per-import alias rows pass |
| [x] T11.3 | Global `aliases` map in `insular.json` | §9.18 global alias rows pass; alias keys validated against HTML element and reserved names |
| [x] T11.4 | Tag collision detection | Duplicate tags produce a `file:line:col` diagnostic |
| [x] T11.5 | Update `examples/gallery` and e2e tests for nested components | Gallery renders and tests pass with nested/aliased components |

### M12 — Deterministic CLI surface

Status: **done**.

| Ticket | Work | Acceptance |
|---|---|---|
| [x] T12.1 | `--json` output for every command that reports state (`check`, `build`, `test`, `gallery`, `component add`/`package`/`generate`/`clone`) | Each command emits a documented JSON schema on stdout; errors go to stderr as JSON when `--json` is passed |
| [x] T12.2 | `--dry-run` for mutating commands (`build`, `package`, `add`, `clone`, `component generate`) | No files are written; stdout/JSON describes the intended changes |
| [x] T12.3 | `insular status [--json]` | Reports project root, components, aliases, themes, lock entries, and pending snapshot baselines |
| [x] T12.4 | `--verify` for `insular test` | Fails if any snapshot is missing, preventing silent acceptance of new baselines in CI |
| [x] T12.5 | Consistent directory argument defaults | All commands document their default directory; the default is printed/JSONed on every run |

### M13 — Developer experience

Status: **done**.

| Ticket | Work | Acceptance |
|---|---|---|
| [x] T13.1 | SSE live reload in `insular dev` | File changes trigger a rebuild; browser receives a `reload` event over SSE and refreshes; only active in dev mode; no production build impact |
| [x] T13.2 | `insular health` project diagnostic command | Reports project structure, component parse/resolve status, snapshot status, lock consistency, and build readiness; exits non-zero on problems; supports `--json` |

### M14 — Component lifecycle updates

Status: **done**.

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| [x] T14.1 | `insular component update <path> [--version]` — update an added component to the remote default or a pinned version, with hash verification, local-modification guard, and `--force` | §9.20 update rows pass | Done |
| [x] T14.2 | `insular component update --all` — plan and confirm updates for every installed component | §9.20 `--all` row passes | Done |
| [x] T14.3 | `insular component downgrade <path> --version` — explicit downgrade with target < current enforcement | §9.20 downgrade rows pass | Done |

The analyzer and interpreter built in M1 are the foundation of M5; codegen must not duplicate them. Nothing in M0–M4 may add a dependency or a syntax that 0.2 would have to break.

### M15 — Static-site enhancements

Status: **done**.

| Ticket | Work | Acceptance |
|---|---|---|
| T15.1 | Dynamic file-based routes: `pages/<path>/[param].html` with a JSON sidecar that drives page generation | §9.21 dynamic-route rows pass; every required sidecar validation has a diagnostic test |
| T15.2 | Data collections: `collections/<name>/<record>.json` exposed as `collections.<name>` in templates | §9.24 collection rows pass; records sort by filename; malformed records produce diagnostics |
| T15.3 | Sitemap and robots generation: `dist/sitemap.xml` and `dist/robots.txt` from `site.url` and `site.sitemap.exclude` | §9.22 sitemap rows pass; missing `site.url` skips generation with a warning |
| T15.4 | Content-hashed static assets: hash `static/` files, rewrite references in HTML/component CSS/JS, emit `dist/assets.json`; add `static()`, `components()`, and `root()` path helpers | §9.23 asset-hashing rows pass; two identical builds produce identical hashes and manifest; path helpers resolve to correct output URLs |

### M16 — Markdown content pages

Status: **done** (2026-11-07).

| Ticket | Work | Acceptance |
|---|---|---|
| T16.1 | Markdown indexing: discover `.md` files under `content/`, parse YAML frontmatter, and produce render tasks alongside `pages/` | §9.25 indexing rows pass; malformed frontmatter produces a `file:line:col` diagnostic | Done |
| T16.2 | Markdown-to-HTML rendering: CommonMark + tables + strikethrough + tasklists via `pulldown-cmark`; preserve raw HTML blocks; expose `page.content` (HTML) and `page.markdown` (raw body) | §9.25 rendering rows pass; raw HTML blocks are not escaped | Done |
| T16.3 | Layout selection for content pages: frontmatter `layout`, then `insular.json` default, then JSON sidecar override; `layout: null` opts out | §9.25 layout rows pass | Done |
| T16.4 | Asset references in markdown: rewrite `static(...)` expressions and plain relative paths that resolve inside `static/` through the asset manifest | §9.25 asset rows pass; missing files produce diagnostics | Done |
| T16.5 | Auto-collections from `content/` directories: each immediate subdirectory becomes a collection of its markdown pages | §9.25 collection rows pass; records sorted by filename | Done |
| T16.6 | Optional `.md` output: when `markdown_output: true`, emit a `.md` sibling for every rendered page (markdown body for `.md` sources, best-effort HTML-to-markdown for `.html` sources) | §9.25 markdown-output rows pass | Done |
| T16.7 | Update `insular check`, `insular dev`, and `insular new` scaffolds to include `content/` | `insular check` validates markdown; `insular dev` rebuilds on markdown edits; `insular new` creates a sample `content/` page | Done |

### M17 — Path 2: Rust backend integration

Status: **done** (2026-11-07).

Path 2 is the second product surface of `insular`: a library API that lets any Rust application render the same `.html` components at request time, without the static-site scaffolding (`pages/`, `layouts/`, `content/`, `static/`). It is intended for servers (Axum, Actix, etc.), CLIs, PDF pipelines, and any other Rust context where a view needs to be produced dynamically.

#### Scope ON for Path 2

| Area | Included |
|---|---|
| Component loading | Load components from a directory tree (`components/` by default) with the same flat/directory/versioned conventions as Path 1 |
| Page loading | Load `pages/` templates and render them as views, with a props bag supplied at request time |
| Layout support | Path-2 page rendering respects `layouts/` and the same layout-selection rules as Path 1 (config default, explicit override, `null` to opt out) |
| Rendering | Render a component by tag/name, a page by path/name, or an arbitrary template file, returning `String` HTML or `Vec<mrk::Node>` |
| Props | Pass an untyped `Value`/`Props` bag; support the same expression language as Path 1 |
| Imports | `<link rel="insular-import" href="...">` inside templates resolves relative to the template file or against configured aliases |
| Assets (metadata) | Expose each component's CSS/JS sibling paths so the server can build its own `<head>` / response |
| Islands/salt metadata | Expose which island/view modules and salt features a rendered fragment requires |
| Framework neutrality | No framework-specific response types (`axum::IntoResponse`, etc.) |

#### Scope OFF for Path 2

| Area | Excluded |
|---|---|
| Static site generation | Already Path 1 / `Site` |
| Page sidecars | Props are supplied by the caller; `pages/<stem>.json` is ignored in Path 2 |
| Dynamic routes | The backend framework owns routing; Path 2 renders one page per call |
| Asset pipeline | No hashing, bundling, or serving of CSS/JS; the backend decides how to serve assets |
| Dev server / live reload | Already in `insular dev` / `insular gallery` |
| HTTP request/response helpers | No request context injection, form parsing, or session binding in `insular` |

#### Proposed API shape

```rust
use insular::{ComponentLibrary, Props, Value};

let lib = ComponentLibrary::load("./")?; // loads components/, pages/, layouts/ if present
let props = Props::from(Value::from_json(r#"{"title":"Hi"}"#)?);

// Component fragment as HTML string
let html: String = lib.render("card", &props)?;

// Component fragment as mrk nodes
let nodes = lib.render_nodes("card", &props)?;

// Page as a view (respects layouts/ and injects page.url/page.path metadata)
let html = lib.render_page("about", &props)?;

// Render an arbitrary template file
let html = lib.render_file("./views/email.html", &props)?;
```

#### Open decisions

| # | Question | Options | Recommendation |
|---|---|---|---|
| D1 | Entry-point type name | `ComponentLibrary`, `ViewEngine`, `Renderer`, extend `Site` | `ViewEngine` now that pages are also first-class views |
| D2 | Component lookup | By tag name (requires a registry) or by file path | By tag name for ergonomics; `render_file` for one-offs |
| D3 | Asset exposure | Return raw paths, pre-built `<link>`/`<script>` strings, or a struct | Struct with helper methods (`to_link_tags()`, `to_script_tags()`) |
| D4 | Islands/salt in backend responses | Auto-stamp required runtime metadata, or leave to caller | Expose metadata; caller decides whether to hydrate |
| D5 | Aliases | Reuse `insular.json` aliases or accept aliases in the loader | Accept both: `ViewEngine::load(root)` reads `insular.json` if present; `ViewEngine::builder()` allows overrides |
| D6 | Page lookup | By logical path (`about`), by file path (`pages/about.html`), or both | By logical path; `render_page_file` for one-offs |
| D7 | Layout override for pages | Via a prop key, an explicit parameter, or only config default | Explicit `layout: Option<&str>` parameter on `render_page`; `None` uses config default |

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T17.1 | `ViewEngine` loader: index `components/` (flat, directory, nested, versioned) and build a tag → `ComponentDef` registry | Existing component discovery tests pass against the new registry | Done |
| T17.2 | `ViewEngine::render(tag, props)` → `String` and `render_nodes(tag, props)` → `Vec<mrk::Node>` | Renders a simple imported component with props; diagnostics carry `file:line:col` | Done |
| T17.3 | `ViewEngine::render_file(path, props)` for one-off templates | Renders a template that uses `<link rel="insular-import">` resolved relative to the file | Done |
| T17.4 | Asset metadata API: list CSS/JS siblings for a component | A backend can construct a complete HTML document around a fragment | Done |
| T17.5 | `ViewEngine::render_page(name, props, layout)` with `layouts/` support | Renders a page through the configured layout; missing layout is an error; full-document pages refuse layouts | Done |
| T17.6 | Integration example: `examples/backend-axum/` showing a minimal Axum app that renders an insular page per route | Builds and runs with `cargo run`; routes return full HTML documents with linked assets | Done |

### M18 — ViewEngine markdown/collections support

Status: **done** (2026-11-07).

Path 2 already supports HTML pages and components. M18 extends `ViewEngine` so a backend can also render markdown content pages and consume the same `collections` and `content` data that the static-site builder produces.

#### Scope ON for M18

| Area | Included |
|---|---|
| Collections | `ViewEngine` indexes `collections/` and `content/` and exposes them as the `collections` prop, identical to `Site` |
| HTML page collections | `render_page` injects `collections` into the props bag |
| Markdown content pages | New `render_content(name, props, layout)` method reads `content/<name>.md`, parses frontmatter, and renders through a layout |
| Content props | Injected `page` prop carries `path`, `url`, `content` (rendered HTML), and `markdown` (raw body) |
| Sidecars | `content/<name>.json` is merged into the props for a content page, same precedence as static-site markdown pages |
| Layout selection | Same rules as `render_page`: `None` uses config default, `Some(Some(name))` forces a layout, `Some(None)` opts out |

#### Scope OFF for M18

| Area | Excluded |
|---|---|
| Asset URL rewriting in markdown | URLs in markdown bodies are emitted as-is; no `static()`/`components()` rewriting |
| Dynamic routes | Backend owns routing; `render_content` renders one content page per call |
| Markdown output generation | Only HTML rendering from markdown; no companion `.md` output |

#### API additions

```rust
// Render a markdown content page by logical name.
let html = engine.render_content("blog/hello", &props, None)?;

// Render to mrk nodes.
let nodes = engine.render_content_nodes("blog/hello", &props, None)?;
```

`render_page` continues to work for `pages/*.html` and now also injects `collections`.

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T18.1 | Index `collections/` and `content/` in `ViewEngine::load` | `ViewEngine` stores parsed collections and content entries | Done |
| T18.2 | Inject `collections` (and `data/`) into `render_page` props | A page template can use `{{ collections.blog[0].title }}` and `{{ nav.from }}` | Done |
| T18.3 | Add `render_content` and `render_content_nodes` | `content/blog/hello.md` renders through a layout with `<slot></slot>` receiving the body | Done |
| T18.4 | Content sidecar support | `content/blog/hello.json` is merged into content page props | Done |
| T18.5 | Tests and docs | New unit tests in `view_engine.rs`; README updated | Done |

#### Notes for the next milestone (islands/salt in dynamic responses)

For salt `get`/`request` actions against a backend endpoint, consider adding a directive or helper so the request can ask for a **partial** (a component fragment or a page slot) instead of the full page HTML. This lets an endpoint reuse the same view for both full-page and htmx-style partial responses.

### M19 — Islands/salt in dynamic backend responses

Status: **done**.

M19 extends Path 2 so a backend can render pages and components that use islands and salt, know exactly which client assets are required, and serve them. It also seeds the component-fragment convention used by salt bridge actions.

#### Scope ON for M19

| Area | Included |
|---|---|
| Metadata | `ViewEngine` returns `RenderMetadata` (island names + salt usage) alongside rendered HTML/nodes |
| Asset helpers | `island_view_js(name)`, `island_assets(name)`, and `salt_bundle(usage)` on `ViewEngine` |
| Tag injection | Document use of `island_assets::inject_island_assets` and `salt_assets::inject_salt_script` in backends |
| Partial convention | `X-Insular-Component` header; backend example returns a component fragment instead of a full page when the header is present |
| Example | `examples/backend-axum` serves island runtime modules, generated view modules, sibling assets, and a component-fragment endpoint |

#### Scope OFF for M19

| Area | Excluded |
|---|---|
| Built-in HTTP server | `insular` crate stays framework-neutral; asset serving lives in the backend example |
| Framework responses | No `axum::IntoResponse` or similar in `insular` |
| Asset hashing | Backends serve assets by island name; hashing is a future optimization |

#### API additions

```rust
use insular::{RenderMetadata, SaltUsage, ViewEngine};

let engine = ViewEngine::load("./")?;
let (html, meta) = engine.render_page_with_metadata("index", &props, None)?;

// Serve these from the backend:
//   /islands/{name}.view.js   -> engine.island_view_js(name)
//   /islands/{name}.css       -> engine.island_assets(name).css
//   /islands/{name}.js        -> engine.island_assets(name).js
//   /islands/runtime.js       -> island_assets::RUNTIME_MODULES
//   /salt/{hash}              -> engine.salt_bundle(&meta.salt)
```

For component fragments, a salt bridge request sends `X-Insular-Component: true`; the backend endpoint returns `engine.render("card", &props)?` instead of a full page. Use `get.component(url, target?, swap?)` as a shortcut.

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T19.1 | Add `RenderMetadata` and `render_*_with_metadata` methods | `render_page_with_metadata` returns HTML plus island names and salt usage | Done |
| T19.2 | Add `island_view_js`, `island_assets`, and `salt_bundle` helpers | Backend can generate every asset referenced by `RenderMetadata` | Done |
| T19.3 | Update `examples/backend-axum` to serve island/salt assets and a component-fragment endpoint | `curl -H "X-Insular-Component: true" http://localhost:3000/card` returns a fragment | Done |
| T19.4 | Tests and docs | Unit tests for metadata; README/PLAN.md updated | Done |

### M20 — Bridge, transitions, images, and diagnostic snippets

Status: **done**.

M20 adds four client-side features and one CLI quality-of-life feature. `bridge-links` turns ordinary links and forms into bridge-powered navigation. `view-transitions` wraps bridge swaps in `document.startViewTransition()` when available. `bridge-stream` pushes fragment updates from the server over SSE. `images` processes `assets/images/` into responsive, optionally modern-format variants. Diagnostic snippets print the offending source lines with every `file:line:col` error.

#### Scope ON for M20

| Area | Included |
|---|---|
| `bridge-links` | Opt-in `:bridge` directive on `<a>` and `<form>`; bridge fetch + swap; optional global intercept mode |
| `view-transitions` | Wrap bridge swaps in `document.startViewTransition()` when supported; graceful fallback |
| `bridge-stream` | `EventSource`-based SSE endpoint that dispatches `insular:render` fragments to selectors |
| `images` | `assets/images/` source; resize to configured widths; emit JPEG/PNG variants plus opt-in WebP/AVIF; `asset()` helper |
| Diagnostics | CLI prints the offending source lines, line numbers, and a caret under the error column |

#### Scope OFF for M20

| Area | Excluded |
|---|---|
| Global bridge-links by default | Global intercept is opt-in via config or body attribute, not the default |
| AVIF by default | AVIF/WebP generation is opt-in per site because of build-time cost |
| Image art direction | No `<picture>` element generation; only `srcset` width/format descriptors |
| Runtime image lazy-loading | No `loading="lazy"` injection; authors control that |

#### API / authoring additions

```html
<!-- Opt-in bridge link -->
<a :bridge href="/about">About</a>

<!-- Opt-in bridge form -->
<form :bridge action="/search" method="get">
  <input name="q" />
</form>

<!-- Image referenced via helper; build rewrites to hashed, srcset-enabled output -->
<img src="{{ asset('images/hero.jpg') }}" alt="Hero" />
```

```json
// insular.json
{
  "site": { "title": "Example" },
  "images": {
    "widths": [400, 800, 1200],
    "formats": ["webp", "avif"]
  }
}
```

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T20.1 | `bridge-links` module and `:bridge` directive | `<a :bridge>` and `<form :bridge>` fetch and swap without a full reload | Done |
| T20.2 | `view-transitions` wrapper | Bridge swaps use `document.startViewTransition()` when available | Done |
| T20.3 | `bridge-stream` SSE client | `EventSource` connection dispatches `insular:render` events to target selectors | Done |
| T20.4 | `images` build pipeline | `assets/images/` files produce hashed variants in `dist/static/images/` and `asset()` resolves them | Done |
| T20.5 | CLI diagnostic snippets | Every error shows the source lines and a caret at the reported column | Done |

---

### M21 — Shell completions and Language Server

Status: **T21.1–T21.6 done**.

M21 adds two editor/CLI quality-of-life features. Shell completions let users generate completion scripts for common shells from the existing `clap` command tree. The Language Server provides IDE support for insular templates using the same analyzer that powers the build.

#### Scope ON for M21

| Area | Included |
|---|---|
| Shell completions | `insular completions <shell>` prints a completion script for bash, zsh, fish, PowerShell, and elvish |
| LSP diagnostics | Publish analyzer diagnostics for open `.html` files |
| LSP go-to-definition | Jump from a component tag to its `.html` file |
| LSP prop autocomplete | Suggest prop names inside a component tag |
| LSP hover | Show prop and directive documentation |

#### Scope OFF for M21

| Area | Excluded |
|---|---|
| LSP rename | Rename component tags across the project; deferred to a later milestone |
| LSP formatting | Rely on editor HTML formatters for now |
| LSP code actions | No quick fixes or refactorings in v1 |
| Global bridge-links intercept | Already deferred from M20 |

#### API / authoring additions

```sh
# Generate and install shell completions
insular completions bash > /usr/local/etc/bash_completion.d/insular
insular completions zsh > /usr/share/zsh/site-functions/_insular
insular completions fish > ~/.config/fish/completions/insular.fish
```

```sh
# Start the language server (stdio is the default transport)
insular-lsp
# or
insular lsp
```

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T21.1 | Shell completions command | `insular completions <shell>` prints a working completion script | Done |
| T21.2 | LSP crate scaffold | `insular-lsp` starts and responds to `initialize` over stdio | Done |
| T21.3 | LSP diagnostics | Open a page with an error; editor shows it within 1 s | Done |
| T21.4 | Component go-to-definition | Ctrl+click a component tag jumps to its `.html` file | Done |
| T21.5 | Prop autocomplete | Inside `<my-comp \|`, get prop names from component analysis | Done |
| T21.6 | Hover for props/directives | Hover over `:bridge` or a prop shows docs | Done |

---

### M22 — v0.3 compile-time codegen with `mrk-*`

Status: **done**.

v0.2 ships typed builders that still parse `.html` at runtime. v0.3 rewrites `insular-macros` to generate static `mrk_components::Component` trees at compile time, backed by extensions to `mrk-components` and `mrk-ir` that we own and co-design. `mrk-css` is integrated optionally for design-token/CSS processing.

#### Scope ON for v0.3

| Area | Included |
|---|---|
| `mrk-components` extensions | `PropType::Nodes`/`Null`, `Expr::Slot`, `Expr::If`, `Expr::Each`, `Expr::Eval` |
| `mrk-ir` extensions | Wire-format support for the new `PropType`/`Expr` variants |
| `insular-macros` rewrite | Static codegen from analyzed HTML to `mrk_components::Component`; keep v0.2 public API |
| Parity | Interpreter and generated `Component::render` produce byte-identical output for every fixture |
| `mrk-css` integration | Opt-in build-time CSS validation and design-token generation |

#### Scope OFF for v0.3

| Area | Excluded |
|---|---|
| New component syntax | v0.1/v0.2 `.html` syntax is frozen; v0.3 only changes how it compiles |
| Breaking builder API | `Card::new().title(...).render()` stays source-compatible |
| Mandatory CSS processing | `mrk-css` is opt-in via `insular.json` |

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T22.1 | Wire `mrk-components`/`mrk-ir` into insular workspace | `cargo check -p insular-macros` resolves local `mrk-*` crates; commits land in both repos | Done |
| T22.2 | Extend `mrk-components` for insular features | New `PropType`/`Expr` variants render correctly with standalone tests in `mrk-components` | Done |
| T22.3 | Update `mrk-ir` codec | Round-trip encode/decode of extended components passes; `mrk-components` tests still pass | Done |
| T22.4 | Rewrite `insular-macros` codegen | `components!("..." as ui)` emits static builders; `examples/app` builds and renders | Done |
| T22.5 | Parity harness | Every fixture and gallery component matches interpreter output; test fails on divergence | Done |
| T22.6 | `mrk-css` opt-in integration | `insular check` reports CSS syntax errors when enabled; design-token pass generates expected variables | Done |
| T22.7 | v0.3 release prep | `cargo test --workspace`, `cargo machete`, gallery e2e pass; version bumped to `0.3.0` | Done |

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
| `mrk-html` | no third-party crates; `mrk` (first-party) only |
| `insular-core` | `mrk`, `mrk-html` |
| `insular` | `insular-core`, `mrk`, `oxc_allocator`, `oxc_codegen`, `oxc_parser`, `oxc_semantic`, `oxc_span`, `oxc_transformer`, `image`, `ravif` |
| `insular-macros` (0.2) | `insular-core`, `proc-macro2`, `quote` |
| `insular-cli` | anything reasonable (`axum`, `notify`, …) |
| dev-dependencies | prefer none; `trybuild` allowed in 0.2 |

### Git and release

- MIT license, `LICENSE-MIT` at the workspace root.
- Edition 2024, MSRV 1.88, `rust-version = "1.88"` in every crate.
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

Sibling path dependencies during development. Path dependencies always carry a `version`, matching the `mrk-pdf` pattern, so a published crate resolves the registry copy:

```toml
[workspace.dependencies]
mrk = { path = "../mrk", version = "0.10" }
mrk-html = { path = "../mrk-html", version = "0.1.0" }
mrk-components = { path = "../mrk-components", version = "0.0.1" }
mrk-css = { path = "../mrk-css", version = "0.1.5" }
insular-core = { path = "crates/insular-core", version = "0.3.0" }
insular = { path = "crates/insular", version = "0.3.0" }
insular-macros = { path = "crates/insular-macros", version = "0.3.0" }
insular-lsp = { path = "crates/insular-lsp", version = "0.3.0" }
```

`insular-cli` is excluded from publishing; `insular-core`, `insular`, `insular-macros`, and `mrk-html` are published. `mrk-components`, `mrk-ir`, and `mrk-css` are co-owned first-party crates.

---

## 16. Worked example (target behavior)

`examples/site` is checked into the repo and is the normative v0.1 fixture: integration tests build it and compare the output tree and bytes. This section mirrors those files.

### `examples/site/insular.json`

```json
{
  "site": { "title": "Acme", "base_url": "https://example.com" },
  "out": "dist",
  "layout": "base",
  "url_style": "pretty",
  "prop_check": "strict"
}
```

### `examples/site/data/nav.json`

```json
[
  { "href": "/", "label": "Home" },
  { "href": "/about/", "label": "About" }
]
```

### `examples/site/pages/index.json`

```json
{
  "title": "Home",
  "users": [
    { "id": 7, "name": "Ada", "avatar_url": "/a.png" },
    { "id": 8, "name": "Grace", "avatar_url": "/g.png" }
  ]
}
```

### `examples/site/pages/index.html`

```html
<link rel="insular-import" href="../components/card.html">

<template slot="aside">
  <aside class="rail">Built with insular.</aside>
</template>

<h1>{{ title }}</h1>
<card :each="(user, i) in users" user="{{ user }}">
  <p>Member #{{ i }}</p>
  <template slot="footer">
    <a href="/users/{{ user.id }}">Profile</a>
  </template>
</card>
```

The config default layout applies, the `<template slot="aside">` fills the layout's `aside` slot, and everything else fills the default slot.

### `examples/site/pages/about.json` and `about.html`

```json
{
  "title": "About",
  "layout": null
}
```

```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>{{ title }} · {{ site.title }}</title>
  </head>
  <body>
    <h1>{{ title }}</h1>
  </body>
</html>
```

`"layout": null` is required: the config default is `base`, and a full-document page cannot use a layout.

### `examples/site/layouts/base.html`

```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>{{ title }} · {{ site.title }}</title>
    <link rel="stylesheet" href="/style.css">
  </head>
  <body>
    <nav>
      <a :each="item in nav" href="{{ item.href }}">{{ item.label }}</a>
    </nav>
    <main>
      <slot></slot>
    </main>
    <slot name="aside"></slot>
  </body>
</html>
```

`title`, `site`, and `nav` are all page props under the merge rule in §7.3.

### `examples/site/components/avatar.html`

```html
<img class="avatar"
     src="{{ user.avatar_url }}"
     alt="{{ user.name }}"
     width="{{ size }}"
     height="{{ size }}">
```

### `examples/site/components/card.html`

```html
<link rel="insular-import" href="./avatar.html">

<article class="card">
  <header class="card__header">
    <avatar user="{{ user }}" size="32"></avatar>
    <h2 class="card__title">{{ user.name }}</h2>
  </header>

  <div class="card__body">
    <slot>No content provided.</slot>
  </div>

  <footer class="card__footer">
    <slot name="footer">
      <small>Default footer</small>
    </slot>
  </footer>
</article>
```

### Output tree

```
examples/site/dist/
├── about/
│   └── index.html
├── index.html
└── style.css
```

### Rendered `dist/index.html` (shape)

```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>Home · Acme</title>
    <link rel="stylesheet" href="/style.css">
  </head>
  <body>
    <nav>
      <a href="/">Home</a><a href="/about/">About</a>
    </nav>
    <main>
      <h1>Home</h1>
      <article class="card">
        <header class="card__header">
          <img class="avatar" src="/a.png" alt="Ada" width="32" height="32">
          <h2 class="card__title">Ada</h2>
        </header>
        <div class="card__body">
          <p>Member #0</p>
        </div>
        <footer class="card__footer">
          <a href="/users/7">Profile</a>
        </footer>
      </article><article class="card">
        <!-- same shape for Grace -->
      </article>
    </main>
    <aside class="rail">Built with insular.</aside>
  </body>
</html>
```

Whitespace follows the source exactly: the slot's surrounding indentation and the page's own newlines are concatenated verbatim, `:each` repeats only the element, and the `nav` links therefore sit adjacent. The block above is schematic; the test asserts the bytes produced by `Site::build`, not this sketch.

### Rust API (0.2)

```rust
use insular::Renderable;
use insular::value;

insular::components!("components" as ui);

fn main() {
    let users = value![
        { "id" => 7, "name" => "Ada", "avatar_url" => "/a.png" },
        { "id" => 8, "name" => "Grace", "avatar_url" => "/g.png" },
    ];

    let html = ui::Page::new()
        .title("Team")
        .users(users)
        .render();

    println!("{html}");
}
```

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
- Its dependencies (crates, `mrk-html`, MSRV) are available.
- It does not contradict a §11 decision or a §12 resolution.
- Site tickets depend on M1; codegen tickets depend on v0.1 shipping, not just M1.

---

## 18. Deferred ideas (do not implement without a new ticket)

These are not currently scheduled. Ideas that have been implemented (e.g. `insular test`, salt scope, per-page bundles, `insular component add`) are removed from this list and recorded in §9 and §11.

- Elm architecture with JS/TS: island runtime, message loop, virtual DOM, SSR hydration.
- Scoped slots (callee passes data to caller content).
- Typed prop structs and declaration blocks.
- `:bind:attr` spreading and `class:name` / `style:` bindings.
- Function helpers in expressions (`upper()`, `join()`, `default()`).
- Arithmetic and string concatenation in expressions.
- Literal `<template>` / `<slot>` passthrough (`:literal`).
- Localization / message catalogs and multi-language routing.
- Drafts, scheduled publishing, and pagination.
- RSS and Open Graph generation.
- CSS scoping (implemented in decision 130; critical CSS extraction remains deferred).
- Incremental builds.
- Custom per-directory 404 pages and redirect files.
- Minification mode.
- Framework adapters (`axum`, `actix-web`, `rocket`).
- Incremental / watch mode inside a running Rust app.
- A production `serve` command; `gallery` and `dev` are development tools only.
- HTML5 spec error recovery.
- Streaming rendering.
- Web Components / Shadow DOM output.
- Custom user-defined salt actions.
- Salt click modifiers (`@click[shift]`).
- Visual screenshot regression testing (Chromatic-style) for gallery/component previews.



## Appendix A — Syntax quick reference

```html
<!-- imports (top level of a fragment, or direct children of <head>) -->
<link rel="insular-import" href="./card.html">

<!-- interpolation -->
<p>{{ user.name }}</p>
<a href="/u/{{ user.id }}">Profile</a>

<!-- conditionals -->
<div :if="user.active">Active</div>
<div :else-if="user.pending">Pending</div>
<div :else>Inactive</div>

<!-- iteration -->
<li :each="item in items">{{ item }}</li>
<li :each="(item, i) in items">{{ i }}: {{ item }}</li>

<!-- text interpolation and raw html -->
<span>{{ user.name }}</span>
<div :html="trusted_fragment"></div>

<!-- component invocation -->
<card user="{{ user }}" id="main" class="wide">
  <p>Default slot</p>
  <template slot="footer"><small>Footer</small></template>
</card>

<!-- fragment -->
<template :if="show">
  <p>One</p>
  <p>Two</p>
</template>

<!-- island -->
<card :island="user-card" user="{{ user }}"></card>

<!-- slots (definition side) -->
<slot>Fallback</slot>
<slot name="footer">Fallback</slot>
```

## Appendix B — Error message format

`insular check` and `insular build`:

```
error: pages/card.html:12:9: unknown directive `:nope`
   |
12 |   <div :nope="x">…</div>
   |          ^^^^
   |
   = hint: directives are `:each`, `:if`, `:else-if`, `:else`, `:html`, `:island`
```

- The `file:line:col` is relative to the site root and always present.
- Column numbers are 1-based and count characters, not bytes.
- Hints are optional; the message is mandatory.
- `insular check` prints every diagnostic and exits `1`; a clean tree exits `0`.
- In 0.2 the macro emits the same body prefixed with `insular: ` at the macro call site, because stable Rust cannot point a span into the `.html` file.

---

## 19. Salt — lightweight client-only interactivity

Salt is a small client-only layer for adding interactions to regular HTML elements. It sits alongside the Elm-style islands rather than replacing them.

### 19.1 Principles

- Salt bindings are written directly on HTML elements in `.html` templates.
- Salt is **standalone**: it does not import the island runtime.
- Salt **only ships on pages that use it**; salt-only pages load no island code.
- Salt and islands communicate through native browser `CustomEvent`s.
- **Bridge** is a salt sublayer for HTTP requests (HTMX/Hotwire-style) that can be triggered by any salt event.
- The HTML template remains the source of truth; salt attributes are transformed at build time.

### 19.2 Scope for v1

| In v1 | Deferred |
|---|---|
| `@event[filter]` bindings on regular HTML elements | Bindings on component invocations (`<card @click=…>`) |
| Built-in actions: `toggle`, `show`, `hide`, `add-class`, `remove-class`, `send` | Custom user-defined actions |
| Bridge actions: `get`, `post`, `request` | Navigation keys, automatic triggers (`@load`, `@visible`) |
| `scope(kind, selector?)` target helper with `parent`, `closest`, `children`, `siblings` | More scope kinds |
| Modifiers: `.prevent-default`, `.stop-propagation`, `.stop-immediate-propagation` | `.once`, `.passive`, `.capture`, click modifiers |
| Keyboard/modifier filters | Navigation keys |
| Per-page `salt-<hash>.js` bundles, tree-shaken to used features | — |
| Salt outside islands, inside non-island components, and inside island templates | — |

### 19.3 Attribute namespace

All insular-emitted data attributes use the `data-insular-*` prefix:

- `:island` emits `data-insular-island` and `data-insular-props`.
- Salt emits `data-insular-salt-<event>`.

This replaces the earlier `data-insular-island` / `data-insular-props` names.

### 19.4 Syntax

```text
@event.modifier1.modifier2[filter1,filter2]="action(arg1, arg2)"
```

Rules:

- `event` is any DOM event name.
- Modifiers are dot-separated and come after the event name.
- Filters are comma-separated and are **always arrays**, even for one item.
- Filters must not contain whitespace because they live in the attribute name.
- Brackets are optional when there are no filters.
- Actions use function-call syntax with positional arguments.
- A binding must have at least one modifier or one action.

Examples:

```html
<button @click="toggle('.menu', 'open')">Menu</button>
<a href="/" @click.prevent-default>Home</a>
<form @submit.prevent-default="send('.form', 'save')">…</form>
<input @keydown.prevent-default[ctrl,s]="send('.editor', 'save')">
<button @click="get('/partials/menu.html', '#menu', 'innerHTML')">Load menu</button>
<form @submit.prevent-default="post('/api/contact', '#result')">…</form>
<button @click="request({'method': 'DELETE', 'url': '/api/items/1', 'target': '#item-1', 'swap': 'outerHTML'})">Delete</button>
```

### 19.5 Emitted HTML

The analyzer transforms each `@event` attribute into a `data-insular-salt-<event>` attribute containing compact JSON:

```text
data-insular-salt-click='{"m":[],"f":[],"a":["toggle",".menu","open"]}'
```

Keys:

- `m` — modifiers array
- `f` — filters array
- `a` — action array: `[name, ...args]`

### 19.6 Built-in actions

| Action | Signature | Behavior |
|---|---|---|
| `toggle` | `toggle(selector, className)` | Toggle `className` on every matching element. |
| `show` | `show(selector)` | Remove the `hidden` attribute. |
| `hide` | `hide(selector)` | Set the `hidden` attribute. |
| `add-class` | `add-class(selector, className)` | Add `className`. |
| `remove-class` | `remove-class(selector, className)` | Remove `className`. |
| `send` | `send(selector, kind, ...payload)` | Dispatch `CustomEvent('insular:message', { detail: { kind, payload }, bubbles: true })` on every matching element. |
| `get` | `get(url, target?, swap?)` | Fetch `url` with `GET` and insert the response HTML into `target`. |
| `post` | `post(url, target?, swap?)` | Fetch `url` with `POST` and insert the response HTML into `target`. On a `<form>` trigger, sends `FormData` automatically. |
| `request` | `request(options)` | Escape hatch: `options` is a JSON object with `method`, `url`, `target`, `swap`, `body`, `headers`. |

`selector` may be:

- A string selector (resolved with `document.querySelectorAll`).
- An array of string selectors (deduplicated across selectors).
- A `scope(kind, selector?)` target resolved relative to the triggering element.

`scope` kinds:

| Kind | Without selector | With selector |
|---|---|---|
| `parent` | Direct parent element of the trigger. | First ancestor starting from the direct parent that matches the selector. |
| `closest` | The trigger element itself. | First ancestor starting from the trigger (including the trigger) that matches the selector. |
| `children` | All direct children of the trigger. | Direct children of the trigger that match the selector. |
| `siblings` | All siblings of the trigger (excluding itself). | Siblings of the trigger that match the selector. |

`send` examples:

- `send('.form', 'save')` → `{ kind: 'save', payload: [] }`
- `send('.tabs', 'select', 'tab-1')` → `{ kind: 'select', payload: ['tab-1'] }`
- `send(['.menu', '.overlay'], 'close')` → `{ kind: 'close', payload: [] }` to both, deduped
- `send(scope('parent', '.menu'), 'close')` → sends to the closest `.menu` ancestor of the trigger

### 19.6.1 Scope helper

`scope(kind, selector?)` is a build-time target that resolves relative to the element that fired the event. It is encoded into the emitted JSON as `{"_salt_scope":{"kind":"...","selector":"..."}}` and resolved at runtime through a small per-kind registry.

Examples:

```html
<button @click="toggle(scope('parent', '.menu'), 'open')">Open parent menu</button>
<button @click="send(scope('siblings'), 'select')">Select siblings</button>
<button @click="add-class(scope('children', '.item'), 'active')">Activate children</button>
```

Only the scope kinds used on a page are included in its salt bundle; each kind is a separate ESM module for tree-shaking.

### 19.6.2 Bridge sublayer

Bridge actions fetch HTML from the server and swap it into the DOM. They are part of salt so any salt event can trigger them:

```html
<button @mouseover="get('/preview.html', '#tooltip', 'innerHTML')">Hover me</button>
```

**Target resolution:**

- `self` or omitted → the element that owns the binding (`event.currentTarget`).
- `document` → `document.body`.
- Any other string or array → passed to `document.querySelectorAll` and deduplicated.

**Swap values:**

| Value | Behavior |
|---|---|
| `innerHTML` | Replace the target's inner HTML. |
| `outerHTML` | Replace the target itself. |
| `append` | Insert after the target's last child. |
| `prepend` | Insert before the target's first child. |
| `none` | Do not insert; useful for no-UI server side effects. |

**Loading indicator:**

While a bridge request is in flight, the target receives `data-insular-bridge-requesting`. The attribute is removed when the request completes or fails.

**Error handling:**

On network or HTTP error, bridge dispatches `CustomEvent('insular:bridge-error', { detail: { url, error, response? }, bubbles: true })` on the target.

**Hydration:**

After inserting HTML, bridge dispatches `CustomEvent('insular:render', { bubbles: true })` on the target so salt and islands can re-bind newly introduced markup.

### 19.7 Modifiers

Modifiers run after filters match and before the action.

| Modifier | Effect |
|---|---|
| `.prevent-default` | `event.preventDefault()` |
| `.stop-propagation` | `event.stopPropagation()` |
| `.stop-immediate-propagation` | `event.stopImmediatePropagation()` |

Modifiers may appear alone (`@click.stop-propagation`).

### 19.8 Filters

Filter vocabulary for v1:

- **Keys:** `esc`, `enter`, `space`, `tab`, `up`, `down`, `left`, `right`, `backspace`, `del`, plus any single character `a`–`z`, `0`–`9`.
- **Modifiers:** `ctrl`, `alt`, `shift`, `meta`.

Rules:

- Filters are always arrays.
- Named keys map to DOM `event.key` values.
- Character keys are matched case-insensitively.
- Modifiers match DOM modifier flags.
- All filters in one binding are AND-ed.

Examples:

```html
<input @keydown[esc]="send('.modal', 'close')">
<input @keydown[ctrl,s]="send('.editor', 'save')">
```

### 19.9 Event listener model

- Salt attaches one listener per element per event.
- The runtime scans `data-insular-salt-*` attributes and binds handlers at `salt.mount(scope)`.
- `salt.mount(document)` runs on page load.
- The island runtime calls `salt.mount(root)` after each render so bindings are re-attached.
- Old handlers are tracked per element and removed before re-binding.

### 19.10 Module structure

```
js/salt/
├── src/
│   ├── core.ts          # scan, bind, unbind
│   ├── bridge.ts        # shared bridge request/swap/hydrate logic
│   ├── targets.ts       # selector / self / document / scope resolution
│   ├── scopes.ts        # scope target types and discriminator
│   ├── actions/
│   │   ├── toggle.ts
│   │   ├── show.ts
│   │   ├── hide.ts
│   │   ├── add-class.ts
│   │   ├── remove-class.ts
│   │   ├── send.ts
│   │   ├── get.ts
│   │   ├── post.ts
│   │   └── request.ts
│   ├── modifiers/
│   │   ├── prevent-default.ts
│   │   ├── stop-propagation.ts
│   │   └── stop-immediate-propagation.ts
│   ├── filters/
│   │   └── keyboard.ts
│   └── scopes/
│       ├── parent.ts
│       ├── closest.ts
│       ├── children.ts
│       └── siblings.ts
```

The build scans each rendered page, collects the used actions, modifiers, and scope kinds, and emits a per-page `salt-<hash>.js` bundle containing `core` plus only the feature modules used on that page. Pages with identical usage share a bundle; pages with no salt emit no salt script. Bridge ships `bridge.ts` plus the used bridge actions whenever `get`, `post`, or `request` appears on a page.

### 19.11 Salt ↔ islands

- Salt `send` dispatches `CustomEvent('insular:message', { detail: { kind, payload }, bubbles: true })`.
- Islands receive it through their own `Listen.on('insular:message', …)`.
- Bridge dispatches `CustomEvent('insular:render', { bubbles: true })` on the target after swapping HTML, so salt and islands re-bind newly introduced markup.
- Bridge dispatches `CustomEvent('insular:bridge-error', { detail: { url, error, response? }, bubbles: true })` on the target when a request fails.
- Islands can emit arbitrary `CustomEvent`s; salt does not listen to them in v1.

### 19.12 Directives

- **Remove `:text`.** Interpolation (`{{ }}`) covers the same use case.
- **Keep `:html`** as the explicit raw escape hatch.

### 19.13 Testing and size budget

- The salt runtime has its own Vitest suite under `js/salt/tests/`.
- The generated `salt-<hash>.js` bundles are validated by the Rust build pipeline:
  - `salt_assets::generate_bundle` produces valid JavaScript (parsed with `oxc_parser`).
  - The bundle runs to completion under Deno with a minimal DOM mock.
  - A size budget is enforced by `js/salt/scripts/check-size.sh` (20 KiB raw, 10 KiB gzipped for the worst-case full bundle including bridge and all scope kinds).
- `insular test` generates `.snapshot.salt.js` for any fixture whose rendered HTML contains salt bindings, catching regressions in the bundle generator.
- `insular gallery` renders salt-enabled component previews by injecting the tree-shaken salt bundle inline before `</body>`.
