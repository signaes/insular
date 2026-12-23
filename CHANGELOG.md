# Changelog

All notable changes to insular are recorded here. Releases are pre-release
alpha versions until 1.0.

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
