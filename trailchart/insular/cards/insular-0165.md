+++
id = "insular-0165"
title = "Emit island assets for every island declared in the template graph"
state = "done"
owner = "opencode"
attempts = 2
created = "2026-12-30T14:09:02Z"
+++

SDK builds plan island assets from data-insular-island markers found in rendered static pages. An island invocation behind a conditional or dynamic state that the build-time page fixture does not render is omitted from dist/islands, so runtime-rendered pages that do show it reference a missing island module. Union the island definitions collected during page template analysis with rendered island markers when planning island assets and report the emitted count, with a build test for an island inside a false conditional.

## Done evidence

island_names_for_plan unions rendered markers with declared template island definitions; build tests cover false condition, dynamic/each, layout/markdown, nested component, TSX fragment, and dry-run/island count; docs and PLAN §11 row 196 updated; ./scripts/check.sh green with 100% lines/functions
