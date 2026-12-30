+++
id = "insular-0165"
title = "Emit island assets for every island declared in the template graph"
state = "in_progress"
owner = "hermes"
claimed_at = "2026-12-30T14:09:02Z"
attempts = 1
created = "2026-12-30T14:09:02Z"
+++

SDK builds plan island assets from data-insular-island markers found in rendered static pages. An island invocation behind a conditional or dynamic state that the build-time page fixture does not render is omitted from dist/islands, so runtime-rendered pages that do show it reference a missing island module. Union the island definitions collected during page template analysis with rendered island markers when planning island assets and report the emitted count, with a build test for an island inside a false conditional.
