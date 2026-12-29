+++
id = "insular-0145"
title = "Explore a declarative props/state/transition component model authored in TSX"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T18:27:11Z"
+++

Evaluate authoring Insular components in TSX where props and local state are typed, render is a pure function, and interactions are named transitions that either change local state or call a server action through salt/bridge. Compile TSX at build time into the existing server-rendered HTML plus a small island runtime so pages stay static HTML and fragment swaps remain the action transport. Consolidate spikes 001-009 (builder API, oxc lowering, Node/Deno runtime adapter, npm imports, island bundling, determinism, Rust type/lint, TSX/HTML interop) into one component model spec, compiler pipeline and component manifest; the standalone pilot is tracked in insular-0147.

## Done evidence

Spike 010 validated: unified model spec + pipeline stages lower/import/purity/lint/tsrs/manifest on counter-card and price-tag with deterministic components.json; HTML/TSX interop and runtime adapter proven in spikes 004-007.
