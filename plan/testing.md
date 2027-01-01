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
- [ ] The six workspace crates are published to crates.io in dependency order: `insular-core`, `insular-macros`, `insular`, `insular-email`, `insular-lsp`, and `insular-cli` (decision 159).

---

