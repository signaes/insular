+++
id = "insular-0146"
title = "Generate static HTML for the full props x state matrix of each component"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T18:27:11Z"
+++

For every component, generate a static HTML page for each reachable props and state combination so states are renderable without JS. Use this matrix for golden snapshots, accessibility checks, visual regression and design review. Model state as a bounded sum type so impossible combinations do not exist, keep data fixtures separate from state, and record which transitions connect states.

## Approach

Each generated cell must be produced by Insular's own render path from the real component source, not hand-written fixture HTML: invoke render(props, state) on the actual component template/TSX with concrete state values and prop fixtures, so the emitted files are the real component markup with all `{{ … }}`/`:if`/`:each` evaluated and `state.*`/prop references resolved. Actions stay as `data-insular-*` attributes, making the rendered state both the review artifact and the hydration fixture.

Requirements: state is an explicit render input (props, state) -> HTML; rendering is side-effect free and deterministic (sorted collections, stable ids, no clock/locale); component assets use a base path or inline styles; fixtures live next to the component as prop presets (default, empty, long, error) while the state list comes from the declared union so a new state forces a new cell. Emit one directory per component with one HTML file per cell plus an index gallery; verify with golden hashes/screenshots and accessible markup checks. Transitions connect cells and are tested separately by simulating events and asserting the resulting cell.

## Done evidence

Spike 011 validated: generates per-cell static HTML from real render path, gallery, matrix.json hashes/transitions/a11y, deterministic Node rebuild and identical Deno hashes/gallery.
