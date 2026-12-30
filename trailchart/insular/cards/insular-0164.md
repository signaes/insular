+++
id = "insular-0164"
title = "Lower TSX island invocations and hydrate stamped component roots"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-30T12:01:57Z"
+++

TSX template lowering has no way to mark an imported component invocation as an island, component-root island stamps hydrate by nesting a duplicate component root, and island transitions only receive pointer/form events without the original keyboard key. Support an island="name" JSX attribute that lowers to :island="name" on the rendered component call, make the island runtime hydrate a root that already carries data-insular-component in place and patch that root on updates, listen to keydown salt bindings in both island and TSX component runtimes, and pass key through the synthetic transition event. Add lowering, runtime unit and site-build tests with an app-agnostic sample.

## Done evidence

TSX lowering maps island="name" attributes to :island calls with analyzer/render regression tests; component-root island hydration and empty-root fill tested in runtime (436 vitest tests); keydown salt delegation and key forwarding tested; island_module strips duplicate default exports (single-line and multiline test); salt bundles filter unknown transition actions/modifiers/scopes; full ./scripts/check.sh exit 0 with coverage TOTAL 22403 lines / 100.00% and 2234 functions / 100.00%; GLM-5.3-Flash read-only review PASS with non-blocking notes; published 0.6.0-alpha.8 to crates.io for all six crates; tag v0.6.0-alpha.8 pushed to origin and gitlab.
