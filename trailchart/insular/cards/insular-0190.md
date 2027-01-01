+++
id = "insular-0190"
title = "Fix component tag naming docs for TSX components"
state = "idle"
created = "2027-01-01T01:03:03Z"
+++

The component docs currently claim every component's file stem becomes the tag name. That is true for .html, .svg, and directory components, but not for .tsx components.

Reality:
- TSX components must declare a static lowercase name on defineComponent({ name: "..." }); the name must use ASCII lowercase letters, digits and hyphens (crates/insular/src/site/tsx/manifest.rs validate_component_name). That manifest name is the component tag and the name used for emitted artifacts; the source filename only locates the file (e.g. components/counter.tsx with name: "counter-card" is used as <counter-card>). Duplicate names are rejected unless versioned.
- HTML/SVG/directory components still derive their tag from the file/directory stem (or import as=).

Scope:
- Fix crates/insular-cli/docs/components.md introduction ("Their file stem becomes the tag name: components/card.html or components/card.tsx ...") and the TSX components section to state the required name property, validation rules, tag/artifact naming, and filename-vs-tag distinction with a concrete example.
- Fix README.md "Authoring components" wording similarly.
- Grep user docs for any other stale claim that TSX file stems become tags; keep the existing examples aligned (counter.tsx/name "counter" etc).
- No code behavior change; docs only.

Acceptance: docs accurately describe HTML/SVG vs TSX tag naming and validation; ./scripts/check.sh green.
