+++
id = "insular-0144"
title = "Import .svg files as components"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-29T01:41:23Z"
+++

An icon or glyph currently has to be stored as a `.html` component containing one inline `<svg>` root, because imports only accept `.html` files (`<name>.html`, `<name>/<name>.html`) and versioned manifests. A `.svg` file exported from a design tool cannot be imported directly, so templates end up copying raw SVG markup or wrapping the file in an `.html` shell.

Wanted behaviour:
- `<link rel="insular-import" href="{{ components('icons/arrow.svg') }}" />` (and the bare alias form and relative path form) registers the `.svg` file as a component whose tag name is the file stem (`<arrow>`), the same as an `.html` file import; an explicit `as=` name keeps working. Resolution accepts `.svg` in addition to `.html`; any other extension stays an unknown-component error, and a missing `.svg` path reports the file path.
- The component renders the file's root `<svg>` element inline in the page, with the caller's forwarded attributes merged onto that root as for HTML components (`class` and `style` append, `id`, `data-*`, `aria-*` and other forwarded attributes replace) and the `data-insular-component` stamp applied.
- `.svg` component bodies are ordinary component templates, analyzed with the same analyzer as an `.html` component: props from the caller, `{{ … }}` interpolation in text and attributes, `:if` / `:else`, `:each`, forwarded attributes and the `data-insular-component` stamp all work inside the `<svg>` body. Parsing keeps SVG name casing intact (`viewBox`, `linearGradient`, `clipPath`, `stroke-width`, camelCase element names) and renders empty elements as SVG expects (self-closing or paired tags, not HTML void tags). A design-tool export's leading `<?xml …?>` prolog, DOCTYPE/comment header and `xmlns` attributes are accepted so the file renders unmodified when it contains no template syntax.
- The file must parse with exactly one root element and that root must be an `<svg>`; a parse error, multiple roots or a different root element is a diagnostic naming the imported file and tag. Unknown props or malformed expressions inside the `.svg` body report positions in the `.svg` file like any other template.
- Component discovery for runtime hosts (`runtime/components/discover.rs` and everything over it: `ViewEngine::components()`, gallery/scaffold checks, site component scans) recognises `<name>.svg` flat files alongside `<name>.html`, including inside plain subdirectories that are not directory components. When both `<name>.html` and `<name>.svg` exist, the `.html` component wins and a warning is emitted (same pattern as `.ts` over `.js`); document the rule.
- `insular check` and `insular build` know `.svg` components (unknown-component diagnostics still fire for a missing file), include them in the import graph and generated pages, and keep duplicate-import diagnostics working when the same component is imported twice.
- Docs: `crates/insular-cli/docs/components.md` gains `<name>.svg` in the layout table and a short "SVG components" section (templates with props/interpolation/directives, SVG name casing, single `<svg>` root, forward-attribute merging, `.html` wins over `.svg`); `view-engine.md` documents discovery of `.svg` components; add the decision row to `PLAN.md`.

Done when: analyzer, site build, runtime discovery and the view engine all treat `.svg` imports as components with the behaviour above; unit and integration tests cover accepting an `.svg` import and rendering its root with forwarded classes, interpolating a prop in an SVG attribute and text, `:if`/`:each` inside the SVG body, preserving SVG element/attribute casing and self-closing tags, rejecting a malformed, multi-root or non-svg-root file with a diagnostic, discovery listing `.svg` components and `.html` winning with a warning, and an unchanged `.html` component path; `scripts/check.sh` is green with 100% coverage and the docs are updated.

## Done evidence

gate-insular.sh: fmt, clippy (also server), workspace tests, doc, machete, audit, coverage 100% lines/functions, builds, css check, npm checks passed; e2e 107 passed with 1 environment failure (backend-axum a11y hit port 3000 occupied by studio_sh); examples/site check and fresh scaffold new/check/build passed.
