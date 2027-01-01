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
    pub dry_run: bool,          // validate and plan without writing
    pub home: Option<PathBuf>,  // caller-supplied home dir for output validation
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

