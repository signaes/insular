# insular

An HTML and TSX component library for Rust: a static-site generator over `.html`
and `.tsx` pages, layouts, and components, plus typed Rust builders that render
the same components from a Rust backend.

> **Status: alpha / active development.** The API, template syntax, CLI
> surface, and generated output may change before 1.0.

## Documentation

- [Repository README](https://github.com/signaes/insular#readme)
- [Guides](https://github.com/signaes/insular/tree/main/crates/insular-cli/docs)
- [API documentation](https://docs.rs/insular)

## Usage

```toml
[dependencies]
insular = { version = "0.6.0-alpha.15", features = ["macros"] }
```

```rust
insular::components!("components" as ui);

let html = ui::Greeting::new().name("Insular").render();
```

## Features

- `site` (default): the static-site pipeline — `Site`, `BuildOptions`, Rust-only
  TSX lowering/evaluation/type-checking and authoring types, markdown and MDX
  content pages, .md/.mdx component interop, TypeScript transpilation, and image
  processing. Turn it off with `default-features = false` to use `ViewEngine`,
  `Template`, the render metadata helpers (`view_engine::metadata_from_nodes` /
  `metadata_from_html`), the `salt_assets` bundle helpers, and the `mrk`
  re-exports.
- `watch`: the dev build-and-watch loop (`insular::dev::watch`) for embedders;
  included by `site`.
- `macros` (default): the `components!` proc macro.

## License

MIT
