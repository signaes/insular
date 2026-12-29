+++
id = "insular-0145"
title = "Explore a declarative props/state/transition component model authored in TSX"
state = "idle"
created = "2026-12-29T18:27:11Z"
+++

Evaluate authoring Insular components in TSX where props and local state are typed, render is a pure function, and interactions are named transitions that either change local state or call a server action through salt/bridge. Compile TSX at build time into the existing server-rendered HTML plus a small island runtime so catalog pages stay static HTML and fragment swaps remain the action transport. Pilot on the studio_shil admin editor and measure how much hand-written DOM glue it removes.
