+++
id = "insular-0184"
title = "Harden component VNode semantics and child import rewriting"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T19:34:22Z"
+++

Follow-ups from the GLM review of insular-0176 (non-blocking notes):
- `sameVNode` (`diffpatch.ts`) matches components by `component.name` when descriptors differ; two distinct descriptors sharing a name patch into each other carrying old instance state. Require descriptor identity (or document a deliberate HMR exception with tests) and add a name-collision test.
- `patchComponent` ignores a changed reserved `state` prop after mount (renders with `instance.state`); document instance-owned state in `components.md` with a test, or support controlled state updates.
- `applyComponentRoot` forwards root attrs only onto element/fragment roots; a component whose root is another component VNode gets no forwarded props. Support forwarding recursively or add a parity test/diagnostic.
- `client_imports.rs` rewrites imports with string markers (`from "`/`import "`), so comments, template literals or strings containing a matching module path can be altered. Make the scanner skip strings/templates/comments (reusing the robust scanner approach) and add adversarial tests; keep current outputs byte-identical.
- Compiled HTML/SVG child descriptors have no `state` spec, so a reserved `state` prop passed to a stateless child remains in client props while server composition reserves it. Strip or document the reserved name consistently; test.
- Document/test `hasIslandAncestor` behavior for islands nested inside an island subtree after salt swaps; confirm the TSX view-codegen diagnostic exception comment.

Acceptance: tests + docs/PLAN accurate; `./scripts/check.sh` green.

## Done evidence

descriptor-identity matching, instance-owned state docs+tests, recursive forwarding, lexical import scanner with adversarial coverage, nested-island skip after swaps, TSX diagnostic exception test; ./scripts/check.sh green (coverage 100% lines/functions)
