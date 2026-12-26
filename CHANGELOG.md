# Changelog

All notable changes to insular are recorded here. Releases are pre-release
alpha versions until 1.0.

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
