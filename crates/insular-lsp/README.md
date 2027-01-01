# insular-lsp

Language Server Protocol implementation for [insular](https://github.com/signaes/insular)
templates, TSX components, and markdown/MDX content pages. It provides
diagnostics, go-to-definition, autocomplete, and hover over stdio, with the
Rust-only TSX semantic checks and MDX source mapping.

> **Status: alpha / active development.** APIs and editor features may change
> before 1.0.

## Installation

```sh
cargo install insular-lsp --version 0.6.0-alpha.15
```

The installed binary is named `insular-lsp`.

## Documentation

- [Repository README](https://github.com/signaes/insular#readme)
- [LSP guide](https://github.com/signaes/insular/blob/main/crates/insular-cli/docs/lsp.md)
- [API documentation](https://docs.rs/insular-lsp)

## License

MIT
