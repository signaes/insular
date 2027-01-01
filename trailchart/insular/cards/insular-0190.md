+++
id = "insular-0190"
title = "Docs update: TSX tag naming, distribution layouts, bridge guide, and README mentions"
state = "done"
owner = "pi"
attempts = 1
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

Additions beyond the TSX naming correction:
- Update crates/insular-cli/docs/distribution.md "Layout of a versioned component" to include an HTML component layout with an optional type-only types.ts Props sidecar example (button.types.ts beside button.html, or types.ts inside a directory component, export type Props = {...}; note that the convention was validated in spike 013 / card insular-0155 and full enforcement/packaging is tracked in insular-0194) and a full TSX component directory layout (counter/manifest.json, counter.tsx, counter.css, dist/v<version>/manifest.json + counter.tsx + counter.css; TSX manifest name is the tag and versioned TSX compiles in the consumer site).
- Add a dedicated guide crates/insular-cli/docs/bridge.md covering the full bridge surface: :bridge links/forms and config table, popstate history replay, salt bridge actions (get/post/put/delete/patch/request, get/post/put.component), :bridge-stream/SSE, TSX { bridge: ... } transition outcomes, request/submitForm effects with CSRF/form encoding/repeated fields, headers X-Insular-Bridge / X-Insular-Component, swap modes, insular:render and insular:bridge-error events, target resolution/view transitions, and Rust backend/ViewEngine metadata + salt bundle integration; add it to crates/insular-cli/docs/README.md and cross-link from salt.md/components.md.
- Mention bridge in README.md (top feature bullets + dedicated Bridge subsection/link to the guide) with a concise example and pointer to docs/bridge.md.

Acceptance: README/docs accurate for current behavior, link check, ./scripts/check.sh green.

## Done evidence

Docs: TSX naming, bridge guide, distribution layouts

GLM review: blocking docs fixes applied on main in bcc5ade (removed nonexistent base salt put action and csrfToken effect option claims, registered bridge docs topic, corrected TSX naming/stray link/RenderMetadata wording) and 35634de (corrected { state, bridge, effects } combined outcome claim/example in bridge.md); re-review PASS.
