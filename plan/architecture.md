## 6. Architecture


### 6.1 Crate graph

```
insular-core (lib)            # v0.1: Value, JSON, expressions, analyzer, interpreter
├── mrk                       # data model: Node, Element, Renderable, escaping
└── mrk-html                  # HTML parser with spans; no third-party deps (`mrk` only); extracted from mrk-pdf

insular (lib)                 # v0.1: facade, re-exports, site model, dev watch loop
├── insular-core
├── mrk
└── notify / tokio            # optional, behind the `watch` feature (included by `site`)

insular-cli (bin)             # v0.1: new/check/build/dev/gallery
├── insular                   # interpreter + site model + dev watch loop
├── axum / tower-http
└── notify                    # gallery watcher

insular-macros (proc-macro)   # 0.2 only
├── insular-core              # never `insular`: that would close a cycle
├── proc-macro2
└── quote
```

The dev build-and-watch loop lives in `insular::dev` (behind the `watch`
feature, which `site` includes): watched paths, ignore rules, and debounce
timing have one owner, and `insular dev` (including `--no-serve`) wraps it.
`insular-cli` keeps only the HTTP server, SSE handlers, and printing.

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

Create `../mrk-html` as a new crate with no third-party dependencies, derived from `mrk-pdf/src/html.rs`, then migrate `mrk-pdf`. Its only dependency is the first-party `mrk` crate, used by the `to_mrk`/`parse` adapters so the conversion exists once and both `mrk-pdf` and `insular-core` reuse it.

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

