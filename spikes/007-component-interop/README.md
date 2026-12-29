# 007: Component interop — TSX <-> Insular HTML via `<link>`

## Question

Can TSX components import and use both TSX and Insular HTML components, and can a static Insular HTML component import a TSX island through `<link rel="insular-import" href="...tsx">` at build time and pass props into it?

## What is validated

Pipeline (see `run.sh`):

1. **TSX -> JS**: spike 003's oxc lowerer compiles `components/{runtime,type-tag,badge-card,counter-card}.ts(x)` to ESM, rewriting extensionless relative imports to `.js` and `.html` imports to the generated HTML-view module (`rule.html` -> `rule.html.js`).
2. **HTML -> JS view**: `spike-interop html-to-view components/rule.html out/rule.html.js` uses Insular's real `js_view_codegen::generate_view` (via `insular_core::template::analyze`) and resolves its `@insular/runtime` import to the local `scripts/insular-runtime.js` shim.
3. **TSX importing TSX + HTML**: `components/badge-card.tsx` imports `TypeTag` from `./type-tag` (TSX) and `Rule` from `./rule.html` (HTML view) and renders both; the h serializer invokes component descriptors (initial state) and HTML view functions.
4. **HTML `<link>` importing TSX island**: `pages/parent.html` has `<link rel="insular-import" href="{{ components('counter-card.tsx') }}">` and `<counter-card :island="tree" label="Características" tone="focus">`. `scripts/compile-links.mjs` resolves both literal relative `.tsx` hrefs and `{{ components('...tsx') }}` helper hrefs (against the components root), renders the TSX component for its initial state with sentinel prop values (`{{ label }}`, `{{ tone }}` turned into Insular template interpolations), writes the generated HTML component under `out/linked/components/` (or beside the page for literal links), rewrites the link to `{{ components('counter-card.html') }}` (or `./counter-card.html`), and generates an Elm-contract island adapter (`init`/`update`/`view`).
5. **Compile-time HTML render**: `spike-interop render-html out/linked/parent.html --components-root out/linked/components` analyzes and renders the page with Insular's real template engine (`analyze_with_aliases` with the components root): link resolved, props interpolated, island stamped (`data-insular-island="tree"`, `data-insular-props` JSON includes label/tone), salt binding preserved from TSX.
6. **Runtime verification** (`verify-interop.mjs`, Node and Deno): TSX BadgeCard renders TSX TypeTag + HTML Rule markup; island adapter init/view/update renders props and transitions idle -> active(count 1) -> idle.

## Verdict: VALIDATED (core interop paths)

All `run.sh` checks pass, including Deno. The canonical Insular helper is plural `{{ components('path') }}`; singular `{{ component('path') }}` is rejected by Insular's analyzer with the `components('path')` diagnostic (verified by `run.sh`).

## Supported subset / limits
- TSX -> HTML server template generation evaluates `render` at the component's **initial state** with prop sentinels, so props must be used in text/attribute positions (or simple expressions) to become template interpolations. Props driving control flow or array mapping in TSX need either explicit template lowering or a client-island-only server shell.
- HTML -> TSX uses Insular's `js_view_codegen` M8.3 subset: single root element, literal tags, interpolations, `:if`/`:each`/`:html`; child components/slots inside HTML components are rejected by that generator today.
- The generated island adapter maps `update` messages to TSX transition names and passes no props/events into transitions yet; salt message payload/dataset forwarding and asset manifest/serving integration remain follow-ups.
- `call <link>` resolution is build-time only; no runtime resolution of `.tsx` links.
