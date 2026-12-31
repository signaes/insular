+++
id = "insular-0176"
title = "Client component VNodes so island components compose children"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T14:59:11Z"
+++

TSX islands cannot render imported child components on the client: lowering emits `h(Sidebar, props)` while `diffpatch.create` only accepts string tags, so a parent island cannot own and patch a child component tree (server-side rendering already composes children through templates). See research/tsx-declarative-bindings.md (Layer 3, slice 4; book ch. 11). Depends on insular-0172 (fragments) and insular-0173 (state seeding).

Scope:
- Add a component VNode kind to `js/runtime/src/vdom.ts`/`diffpatch.ts`: `h(Descriptor, props, children)` carries a `defineComponent` descriptor; mount creates a child instance, patch updates props and patches its view, destroy cleans up; support keyed child components, fragment/nested children and hydration in place against server markup.
- Ensure salt delegation routes events from children into the owning island's transition table as it does today, without double-mounting nested components (nested `data-insular-component`/`data-insular-island` markers).
- Keep the client VNode shape semantically aligned with server template lowering for child component output (props, attributes, class).
- Tests: nested mount/patch/destroy, parent state change updating child props, a child event reaching the parent transition, keyed child list.
- Update docs (`crates/insular-cli/docs/components.md` TSX section) and keep the runtime within its size budget (or record the decision in PLAN.md §11).

Done when: a TSX island renders an imported child TSX or HTML component, updates its props on parent state change, and handles an event from it with no manual DOM writes; tests and `./scripts/check.sh` are green.

## Done evidence

Added component VNodes (mount/patch/destroy, keys, hydration, server whitespace handling) and TSX/HTML child client modules with rewritten island imports; Rust unit/build tests (part_23, client_imports), 506 runtime Vitest tests, browser probe of built TSX island importing TSX+HTML child updating state/props with no errors, and ./scripts/check.sh exit 0.
