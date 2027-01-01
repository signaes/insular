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
| `:island` | component invocation | island name literal | Stamps `data-insular-island="name"` and `data-insular-props="<json>"` on every component root. Stripped from component props. The component must render at least one element root; a text-only, comment-only, or empty template is an analysis error. |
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
| `:island` on a component whose template (or delegated component) has no element root | error; located diagnostic at the invocation |
| `:version` on a literal HTML element | error |
| `:version` on a non-versioned component | error |
| `:version` referencing a missing version directory | error |
| Unknown `:foo` attribute | error (reserved namespace) |
| `:else` out of chain | error |

Attributes outside the `:` namespace are ordinary HTML attributes. On a component invocation they become props (see 4.8), except the forwarding set.

### 4.5 Expressions

Grammar (EBNF-ish):

```
expr     := conditional
conditional := or ( "?" expr ":" expr )?
or       := and ( "||" and )*
and      := cmp ( "&&" cmp )*
cmp      := coalesce ( ( "==" | "!=" | "<" | "<=" | ">" | ">=" ) coalesce )?
coalesce := unary ( "??" unary )*
unary    := "!" unary | primary
primary  := literal | path | call | array | object | "(" expr ")"
path     := IDENT ( "." ( IDENT | INT ) )*
literal  := STRING | NUMBER | "true" | "false" | "null"
call     := IDENT "(" ( expr ( "," expr )* )? ")"
array    := "[" ( expr ( "," expr )* )? "]"
object   := "{" ( property ( "," property )* )? "}"
property := ( IDENT | STRING | NUMBER ) ":" expr
```

- `IDENT`: `[A-Za-z_][A-Za-z0-9_]*`.
- `INT`: decimal digits. `NUMBER`: integer or float with a dot. Integer literals must fit in an `i64` and float literals must parse to a finite `f64`; overflowing or unparsable literals are lex errors at the literal's starting byte (`invalid number at byte N`).
- `STRING`: single- or double-quoted, with `\\`, `\"`, `\'`, `\n`, `\t`.
- Path indices: `items.0.name` (dot + integer).
- No arithmetic, no method calls, no assignment. Function calls resolve only through the registered helpers (`static`, `components`, `root`, `asset`, `json`, `default`); an unknown helper evaluates to `Null`.
- `??` returns the right operand when the left is `Null`.
- The conditional is right-associative and tests Insular truthiness; only the selected branch is evaluated.
- Array and object literals produce `List` and `Map` values. Object keys are identifiers, strings, or numbers; entries are stored in sorted key order for deterministic output, and a duplicate key keeps the last value.
- Interpolation scanning ignores braces inside single- or double-quoted string literals, including escapes, so a string such as `'a}}b'` does not terminate `{{ … }}`.

Truthiness (used by `:if`, `!`, `&&`, `||`, and `?:`):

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

`class` attributes are the one exception: a `List` or `Map` value is normalized to space-separated class names (Vue `normalizeClass` rules): non-empty strings are kept, falsy entries are dropped, object maps keep keys whose value is truthy (in sorted key order), nested arrays are flattened, and non-string scalars are dropped. Empty lists/maps produce an empty `class=""`. Other attributes keep the compact JSON rule above.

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

