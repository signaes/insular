# insular documentation

> **Status: alpha / active development.** These guides describe the current
> pre-release implementation and may change before 1.0. See the repository
> README for the release status.

This directory contains visual, in-depth guides for the parts of insular that
benefit from diagrams and worked examples. Design specifications and detailed
plans live in the [`plan/`](../../../plan/) directory.

- [Architecture overview](./architecture.md) — how the crates, the build, and
  the client runtime fit together.
- [Build pipeline](./build-pipeline.md) — what happens from `.html`/`.tsx`
  pages and layouts to a static site, including `definePage`/`defineLayout`.
- [Components](./components.md) — component structure, TSX components, pages,
  and layouts, co-located assets, config, declarative motion, and CSS scoping.
- [Design-system tokens](./design-system.md) — `DESIGN.md`, generated token CSS,
  typography defaults, and OKLCH conversion.
- [Development server](./dev.md) — `insular dev`, live reload, the
  watch-only `--no-serve` mode, and the embeddable `insular::dev::watch` API
  for frameworks that serve their own app.
- [Email composition](./email.md) — rendering email-client-safe HTML with
  `insular-email`, `.html` and static `.tsx` email components/templates, the
  built-in `email-*` components, and TSX authoring declarations.
- [Islands](./islands.md) — client-side hydration and the Elm-style island
  runtime.
- [Components in markdown and MDX](./markdown.md) — using Insular components,
  imports, slots, islands, and diagnostics in `content/` markdown pages,
  MDX pages, and MDX/MD components imported from HTML, TSX, and markdown.
- [Patterns cookbook](./patterns.md) — practical recipes for layouts,
  components, data, salt, islands, backends, and email.
- [Salt](./salt.md) — the lightweight sprinkle interactivity layer.
- [Bridge requests, fragments, and streams](./bridge.md) — `:bridge` links and
  forms, Salt bridge actions, SSE updates, TSX bridge outcomes/effects, and Rust
  backend integration.
- [ViewEngine](./view-engine.md) — rendering the same components from a Rust
  backend.
- [Component distribution](./distribution.md) — packaging, adding, cloning, and
  updating versioned components.
- [LSP support](./lsp.md) — IDE features for insular templates, TSX components,
  pages, and layouts, and markdown/MDX content pages.
- [Checks](./checks.md) — the local gate, dependency audit cadence, duplicate
  crates, and feature-flag hygiene.
