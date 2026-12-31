+++
id = "insular-0172"
title = "Fix TSX island fragment rendering and null-safe VNode props"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T14:58:47Z"
+++

TSX lowering emits classic `h(h, null, …)` for JSX fragments (`lower.rs` uses pragma_frag `h`), and `h()` passes explicit null props into `normalizeProps`, which dereferences `props.class`; any TSX component or island whose render returns or contains a fragment therefore throws in the browser while server template lowering handles fragments. See research/tsx-declarative-bindings.md (Finding 2, slice 1).

Scope:
- Give fragments a real VNode kind in the JS runtime (`crates/insular/js/runtime/src/vdom.ts`, diffpatch.ts, island.ts, component.ts): create/mount, patch children, destroy, component-root rendering when `view` is a fragment (hydration, empty-root fill, root patching), and hydration markup comparison.
- Emit a fragment sentinel from TSX lowering (`crates/insular/src/site/tsx/lower.rs`) instead of the `h` tag, and make `h()` treat `null`/`undefined` props as `{}`.
- Keep generated authoring types/tsconfig consistent (`authoring.rs`: jsxFragmentFactory + runtime declarations) and regenerate `js/runtime/dist` through the existing build path.
- Keep server template output unchanged for non-fragment components.
- Tests: runtime unit tests (fragment create/patch/destroy, keyed children inside fragments, root fragment hydration), TSX lowering tests for fragment output, island/auto-mount tests; docs updated if authoring types change.

Done when: a TSX island whose render returns or contains a fragment hydrates and patches without errors; explicit null props work; existing snapshots are unchanged for non-fragment components; `./scripts/check.sh` is green.

## Done evidence

Fragment VNode kind in JS runtime (vdom/diffpatch/island/component) with create/patch/destroy, keyed children, component-root hydration/fill/patching and hydration markup comparison; TSX lowering uses h.fragment sentinel and h() normalizes null/undefined props; authoring types/tsconfig updated; docs/PLAN row 187; runtime 42464 B raw/13774 B gzip under raised 42 KiB budget; 454 runtime tests, TSX/build Rust tests, ./scripts/check.sh green (100% lines/functions)
