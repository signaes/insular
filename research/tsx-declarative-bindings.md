# Declarative bindings and declarative updates for TSX components

Date: 2026-12-30
Status: design record (research only; no source changes made)
Drivers: `studio_shil` admin editor (`app/views/components/*.tsx`); cards insular-0169, insular-0170

## Question

`studio_shil` TSX transitions change the DOM imperatively: they query
`#admin-editor`, toggle `--closing` / `--busy` / `--published` classes, set
`hidden`, write `textContent`, call `focus()`, swap `innerHTML`, animate widths
and reorder DOM nodes. Can Insular offer a Vue/Svelte-style data-binding and
update model so those changes are declared in the TSX template from state,
with transitions only computing the next state (and explicit effects), while
keeping the existing SSR / lowering / island runtime contract?

Primary reference for framework mechanics: *Build a Frontend Web Framework
(From Scratch)* (Manning), chapters 3–4 (VNode, fragments, mount/destroy), 5
(reducer/dispatcher), 9 (stateful components: state → render → patch), 10
(component methods, event binding, host component), 11 (subcomponents via
props and events), 12 (keyed lists), 13 (lifecycle hooks + scheduler), 14
(`nextTick`), 1 (SSR hydration flow).

## Evidence snapshot

### `studio_shil` today

- 17 `.tsx` components under `app/views/components/`, 3,125 lines. 84 DOM
  mutation sites in `editor-behavior.tsx` alone (838 lines).
- Representative site, `app/views/components/catalog-title.tsx:29-46`: its
  `open` transition hides every `.admin-editor-rail-panel`, shows
  `.admin-editor-catalog-panel`, removes `admin-editor-catalog-panel--closing`,
  sets the catalog input value, focuses and selects it. It reaches out of its
  own island and mutates another component's DOM.
- `editor-behavior.tsx` is a hidden `<span>` island whose module-level script
  owns the editor's remaining behavior: `closeCatalogPanel` (`:210`) adds
  `--closing` and waits 140 ms; `syncSidebar` (`:150+`) toggles classes,
  `hidden` and `aria-expanded`; `syncSelection` (`:253`) swaps the editor
  fragment from the server; `enableReorder` (`:342`) mutates DOM order during
  `dragover`; `persistOrder` (`:442`) posts order then swaps and runs a FLIP;
  `focusPendingInputs` (`:464`) focuses inputs; `publishSite` (`:576`) and
  `downloadCatalogPdf` (`:668`) toggle busy/published classes, swap labels and
  animate button width, poll the live site, then restore; `swapTo` (`:137`)
  sets `innerHTML` and pushes history; a document-level submit listener
  intercepts publish/PDF forms.
- `catalog-dialogs.tsx` already demonstrates the good path: `hidden={
  state.dialog !== "duplicate" }` is declarative; only the focus-on-open,
  the network navigation and history stay imperative.
- Page state is server-owned: `src/controllers/admin_catalog.rs:876` passes
  `"state": {"kind": edit…}` and the page passes `state="{{ state }}"` to
  `<admin-editor>`; fragments are fetched with `X-Insular-Bridge` and swapped
  into `#admin-editor`.

### Insular TSX pipeline today

- A TSX component's `render` is lowered twice:
  - server: `lower_template` (`crates/insular/src/site/tsx/template.rs`) turns
    the `render` JSX into an Insular HTML template evaluated in Rust by
    `insular-core`; a component tag renders server-side as the child's
    template (`crates/insular-core/src/template/render/component.rs`);
  - client: `lower_tsx` (`crates/insular/src/site/tsx/lower.rs`) turns the
    whole module into ESM with classic `h()` JSX, and `island_module`
    (`crates/insular/src/site/tsx/pipeline.rs:231-265`) wraps it as an Elm-style
    island module: `init` → `{props, state: state.initial}`, `update` runs the
    transition and returns `[model, {tag:"none"}]` (only `{bridge}` becomes an
    `emit` event), `view` calls `__component.render({props, state})`, `listen`
    delegates `click/input/change/keydown/submit` salt attributes only.
- Two client mount paths exist: `createIsland` (`js/runtime/src/island.ts:128`,
  used by pages through `mountAll` and `/islands/<name>.js`) which already
  executes `IslandEvent`s (`task`, `batch`, `emit`, `focus`, `interval`,
  `animation-frame`; `island.ts:14-22,258`), and `mountTsxComponent`
  (`js/runtime/src/component.ts:125`, used by `autoMountTsxIslands` /
  `dist/tsx/<name>.island.js`) which handles only `{bridge}` and never runs
  island effects. Effect support would have to go through both.
- `patch` (`js/runtime/src/diffpatch.ts`) is a real keyed VDOM patch: captures
  and restores focus and text selection around a patch, patches props, handles
  `value`/`checked` as properties, sets boolean attributes bare and removes
  them when `false`/`null`, and diffs keyed children.
- `vdom.ts` normalizes a `class` array at `h()` time by filtering falsy entries
  and joining with spaces (object maps are not supported).
- `insular-core`'s template expression language (`crates/insular-core/src/expr`)
  has paths, string/number/bool/null literals, calls, `!`, `&&`, `||`, `??`,
  `==`, `!=`, `<`, `<=`, `>`, `>=`. It has no ternary, no array/object
  literals, no arithmetic or string concatenation (the last two are listed as
  deferred in `PLAN.md` §18). `js/runtime/src/expr.ts` mirrors this language
  for generated `.view.js` modules of HTML-component islands.
- Runtime budget (`crates/insular/js/runtime/scripts/check-size.sh`): current
  41,437 B raw / 13,473 B gzip against 41,984 B raw / 16,384 B gzip budgets —
  about 547 B raw headroom, so new runtime behavior needs either trimming or a
  budget decision.

### Probes run (commands and output)

- Build of a TSX probe component with
  `const closing = state.kind === "closing";`
  gives server template
  `<div class="panel" hidden="{{ (state.kind == 'closing') }}">` and SSR page
  `<div class="panel" data-insular-component="card">` (idle) or
  `<div class="panel" hidden aria-expanded data-insular-component="card">`
  when the initial state is `closing`. So:
  - a derived local `const` in `render` already lowers into a template local;
  - boolean attribute interpolations render a bare attribute (`hidden`,
    `aria-expanded`) when truthy and omit it when falsy — `aria-*` bindings
    therefore need string values, not booleans.
- `insular check` on binding forms (all in attribute position):
  - `hidden={state.kind === "closing"}` — accepted.
  - `class={["panel", "panel--static"]}` — accepted (all string literals).
  - `data-x={state.kind}` — accepted.
  - `class={["panel", state.kind === "closing" && "panel--closing"]}` —
    rejected: `TSX template error: unsupported template expression:
    ArrayExpression(…)`.
  - `class={state.kind === "closing" ? "panel panel--closing" : "panel"}` and
    the same ternary in a template literal — rejected:
    `unsupported template expression: ConditionalExpression(…)`.
  - `style={{ width: "10px" }}` — rejected:
    `unsupported template expression: ObjectExpression(…)`.
  - children ternary, template-literal ternary, `&&` children and `.map()`
    are accepted (`lower_child_expression`, `lower_map_call`).
- Node probe against `js/runtime/dist`:
  - `h("div", { class: ["a", false, "b"] })` → prop `class: "a b"`;
    patching it sets `class="a b"`.
  - patching `hidden: true` sets `hidden=""`; `hidden: false` removes it.
  - `style: { width: "10px" }` becomes attribute `style="[object Object]"`.
  - A JSX fragment lowers to `h(h, null, …)`; calling it throws
    `TypeError: Cannot read properties of null (reading 'class')` because
    `normalizeProps(null)` dereferences `props.class`. Any island whose render
    uses a fragment therefore crashes in the browser (server lowering handles
    fragments; client lowering does not).
  - An imported child component in an island render lowers to
    `h(Sidebar, props)` while `diffpatch.create` only calls
    `doc.createElement(vnode.tag)` with a string tag; component VNodes are not
    implemented on the client.
- State plumbing divergence: `render_component`
  (`crates/insular-core/src/template/render/component.rs:31-35,157`) injects
  the component's `default_state` into `component_props` and serializes
  `component_props` (including `state`) into `data-insular-props`, while the
  generated island module's `init` hardcodes `state: component.state.initial`
  (`pipeline.rs:232-235`). A page that passes an explicit `state` prop (as
  `admin-catalog.html` does for `state="{{ state }}"`) is rendered on the
  server from that state, but an islanded component would hydrate from
  `state.initial` instead. The two streams coincide for the current
  `catalog-title`/`catalog-panel` islands only because their states equal
  their initial values.
- Build-output observation: for TSX islands the build also writes
  `dist/islands/<name>.view.js` from the lowered template
  (`crates/insular/src/runtime/js_view_codegen`), but the TSX island module
  currently uses the raw JS `render` as `view`, not that generated module.

## Prior art

### Vue 3

- `reactive`/`ref` proxies track reads; effects/`computed` invalidate on
  writes; a component re-renders when what it read changed. Templates compile
  to render functions; `:class` accepts string, array or object
  (`normalizeClass`); `v-show` toggles display, `v-if` mounts/unmounts;
  `v-model` is a value binding plus input listener; `<Transition>` applies
  enter/leave classes, supports JS hooks and a `done` callback for interruption;
  `<TransitionGroup>` does FLIP; `provide/inject` shares state across a subtree;
  lifecycle hooks (`onMounted`, `onUpdated`, `onUnmounted`, `nextTick`).

### Svelte 5

- Runes: `$state`, `$derived`, `$effect`, `$props`, `$bindable`; the compiler
  emits a static template plus fine-grained update closures (text, attribute,
  `set_class`, list blocks), derived chains run in topological order, and
  effects run after DOM updates in a microtask (with `flushSync`).
  `bind:value`, `in:`/`out:` transitions with parameters and interruption,
  context (`setContext`/`getContext`), `svelte/motion`.

### Book (Build a Frontend Web Framework From Scratch)

- Stateful component class: `state`, `updateState()` merges next state and calls
  `#patch()` which re-renders the view and patches DOM (ch. 9).
- Subcomponents are a VNode type; parents pass props down, children emit
  events up into a dispatcher; `updateProps` patches children (ch. 11).
- Lifecycle hooks run through a scheduler with `nextTick` (chs. 13–14).
- Keyed-list reconciliation (ch. 7, 12); fragments are a VNode kind with
  mount/destroy (ch. 3–4).
- Reducer/dispatcher (ch. 5): events become commands, reducers compute the
  next state. SSR flow: server renders HTML from the same components, client
  hydrates, then state changes patch (ch. 1).

## Findings

1. The imperative code is mostly three different things mixed into
   transitions: (a) **DOM state derivable from UI state** (hidden, closing,
   busy, published, labels, aria, classes, selection), (b) **phases and
   timings** (`closing` then `closed`, `busy` then `published`, label swap,
   typewriter-free timers), and (c) **genuine effects** (focus/select, scroll
   restore, history, storage, fetch/swap, polling, drag, FLIP measurement).
   Only (c) belongs outside the declarative model; (a) and (b) do not.
2. TSX render expressions already project props/state to text, conditionals
   and lists, and a derived local `const` lowers. The binding surface is the
   gap: no ternary/array/object expressions in attributes, no class map, no
   style object, no object-typed props on client components, no
   aria-string convenience, no `data-*` boolean/string rule documented. The
   server template lowering and the client JS render also disagree today on
   fragments, child component tags, and truthiness of arrays/objects (the
   Rust evaluator treats empty list/map as falsy; JS treats them as truthy).
3. The "effects as values" channel already exists in `island.ts`
   (`IslandEvent`: `task`, `batch`, `emit`, `focus`, `interval`,
   `animation-frame`) and is executed by `createIsland`, but the generated TSX
   island adapter only forwards `{bridge}`; the second mount path
   (`mountTsxComponent`) does not run effects at all.
4. An island's initial state is not seeded from the server-rendered state, so
   making a server-stateful component (`admin-editor`) an island would
   currently hydrate an idle state over a server-rendered panel.
5. Islands are leaves: client rendering cannot compose imported components or
   fragments, so a parent component cannot own and patch child components.
   Cross-island coordination is therefore done by DOM queries (as in
   `catalog-title.tsx` and `editor-behavior.tsx`) instead of props down /
   events up or a shared scope.
6. A Rust-evaluated template and a JS render of the same TSX are two
   implementations of one semantics. Vue/Svelte shipping one compile target
   avoid this; Insular must either keep both in a tested lockstep subset or
   collapse the client view onto the generated template view.

## Options weighed

| Option | How it works | Pros | Cons | Verdict |
|---|---|---|---|---|
| A. Proxies/runes for SSR state (Vue `reactive`, Svelte `$state`) | Components declare reactive cells in JS; runtime tracks reads and updates | Closest to Vue/Svelte authoring; fine-grained updates possible | State can no longer be lowered/evaluated by the Rust template; SSR would need a JS engine; SSG snapshots/matrix and serializable state contract break; second state model beside `state()`/transitions | Reject for state; accept only as an internal client mechanism if ever needed |
| B. Pure state projection + declarative bindings + effects (Elm core, Vue/Svelte binding surface) | `render(props, state)` stays pure and lowerable; bindings (class lists/maps, hidden, attrs, value, conditionals) come from state; transitions return next state + declarative effects; runtime patches VDOM | Keeps deterministic SSR, Rust-only toolchain, manifest variants/matrix; small runtime delta (diffpatch already handles most props); matches the book and existing island runtime | Requires extending the expression subset in both evaluators and the class/patch rules; needs effects executor and state seeding; still verbose until deriveds/sugar settle | **Recommended foundation** |
| C. Compile TSX render to static template + fine-grained part closures (Svelte 5 style) | Compiler emits DOM skeleton + per-binding update functions; runtime updates DOM parts directly | Minimal DOM churn; preserves focus naturally; small update cost | New compiler and runtime path; server Rust lowering must emit the same parts; largest change; overlaps card 0161 direction | Keep as later optimization; not first |
| D. Server-driven only (bridge swaps) | Everything persistent goes through fragment swaps; client state only transient | No new state/coordination work; already works (salt bridge) | Cannot cover optimistic open/close, busy phases, drag, focus/scroll persistence; still leaves class/timeout code | Keep for data changes; not sufficient alone |

## Recommended design

Three layers, each independently shippable. The model is Vue/Svelte at the
template boundary and the book's stateful component/Elm core underneath.

### Layer 1 — Declarative bindings from state (no DOM writes in transitions)

The template reads state through native TSX expressions; a transition never
touches an element it does not own; it only returns the next state.

Binding surface to support identically in `lower_template`, the Insular
template evaluator, the client VNode normalizer and `diffpatch`:

| Binding | TSX form | Server template | Client |
|---|---|---|---|
| conditional class tokens | `class={["panel", state.phase === "closing" && "panel--closing"]}` | lower to class normalization builtin (array/object literal or `class_names(...)`) | `vdom.normalizeProps` extends the existing array join to object maps `{ "x": cond }` (Vue `normalizeClass` rules: strings kept, falsy dropped, map keeps truthy keys, nested arrays flattened) |
| `hidden`/boolean attributes | `hidden={state.phase === "closed"}` | already works (bare attr true, omitted false) | already works |
| `aria-*` / `data-*` strings | `aria-expanded={state.open ? "true" : "false"}` | requires ternary in the expression language | native JS; server boolean values must not be used (bare attr) |
| controlled form value | `value={state.value}` / `checked={state.checked}` | attribute interpolation | `diffpatch.setProp` already syncs the property; only write when the VNode value changed (do not clobber the caret on unrelated renders; keep `captureFocus`/`restoreFocus`) |
| list | `{items.map((item) => <li key={item.id}>…</li>)}` | `:each` exists; key is skipped server-side (fine) | keyed `patchChildren` exists |
| derived values in render | `const closing = state.phase === "closing";` then use `closing` | already lowers to a template local | native JS; must stay inside the shared expression subset |
| styles | **not** arbitrary `style={{…}}`; use token classes, CSS custom properties or motion components (card 0169) | reject `style` object with a diagnostic instead of `[object Object]` | same |

Expression subset to add in lockstep to `crates/insular-core/src/expr` and
`js/runtime/src/expr.ts` (and emit from `lower_template`):
ternary (`Conditional`), array literal, object literal; a `class_names`
builtin in `Insular`'s `ExprFunctions` and the JS mirror, or normalize in both
from the literals. Keep one documented rule set for the subset, including the
truthiness caveat (avoid `&&`/`||`/ternary on arrays/objects where Rust and JS
would disagree, or make the TSX expression subset compile through the same
semantics — see Open decisions).

Also fix the two client lowering divergences that block composition and
conditional JSX: fragments (`h(h, null, …)` currently throws) and component
tags in island render.

### Layer 2 — Transitions return next state plus effects

Keep `TransitionResult` backwards compatible and add an effects channel:

```ts
export type Effect =
  | { readonly t: "focus"; readonly selector: string; readonly select?: boolean }
  | { readonly t: "scrollIntoView"; readonly selector: string; readonly block?: "center" }
  | { readonly t: "after"; readonly ms: number; readonly action: string; readonly arg?: unknown }
  | { readonly t: "animationend"; readonly selector: string; readonly action: string }
  | { readonly t: "request"; readonly url: string; readonly method?: "GET" | "POST";
      readonly form?: string; readonly target: string; readonly swap?: string;
      readonly history?: "push" | "replace" | "none";
      readonly onError?: string; readonly onDone?: string }
  | { readonly t: "history"; readonly url: string; readonly mode: "push" | "replace" }
  | { readonly t: "storage"; readonly area: "session" | "local";
      readonly op: "set" | "remove"; readonly key: string; readonly value?: string }
  | { readonly t: "emit"; readonly name: string; readonly detail?: unknown };

export type TransitionResult<State> =
  | State
  | { readonly state: State; readonly effects?: readonly Effect[] }
  | { readonly bridge: BridgeCommand; readonly effects?: readonly Effect[] };
```

Ergonomic constructors exported from `@insular/runtime`
(`after(ms, action)`, `focusOn(selector, {select})`, `submitForm(...)`, …) and
typed in the generated `.insular/runtime.d.ts`. Runtime mapping:

- `Emit`/`focus`/`task` reuse `IslandEvent` and `runIslandEvent` in
  `island.ts`; extend `IslandEvent` with `after` (`setTimeout` returning the
  follow-up message into `send`), `animationend` (one-shot listener), `request`
  (reuse `submitBridge` from `js/runtime/src/bridge.ts` with `X-Insular-Bridge`
  and the existing swap/history logic), `history`, `storage`. `mountTsxComponent`
  gains the same executor or is folded into `createIsland` so there is one path.
- Follow-up messages from timers/requests are ordinary messages that re-enter
  the same reducer. Stale timers are filtered by the transition itself: a
  `closed({state})` transition only acts when `state.phase === "closing"`,
  exactly the Elm pattern; no timer bookkeeping is required. Animate out by
  moving to a `closing` phase, rendering the `--closing` class from state, and
  having `after(140, "closed")` or `animationend` move to `closed`. Under
  reduced motion the transition can skip the `closing` phase directly.
- Effect execution order: focus/emit/history after render; `after` scheduled
  once; requests debounced by state guard (`phase: "busy"` ignores re-submit).
  Everything deterministic; reduced motion checked at the effect edge, not in
  render.

This directly covers: catalog panel close (`--closing` + 140 ms), modal close
(220 ms + `animationend`), focus/select in `catalog-title` and dialogs,
publish/PDF server POST + swap + polling follow-up, history push/replace,
preview scroll session storage.

### Layer 3 — Ownership and coordination

The catalog-title example fails because state is owned by a page component
(`admin-editor`) that is not an island, while the button that changes it is a
separate island that reaches into the page. Two compliant shapes:

1. **Component tree island (recommended end state).** Make the interactive
   region one island: `admin-editor` (or a dedicated editor shell) owns the
   editor UI state; its `render` composes `CatalogPanel`, `NamePanel`,
   `Sidebar`, etc. as components; children receive props and dispatch events
   up (callback props, or the existing salt delegation which already resolves
   any `data-insular-salt-*` inside the island root into the owning component's
   transition table). Required runtime work, matching the book:
   - fragment VNode support (`lower_tsx` pragma fix + VNode/mount/patch);
   - component VNode kind in the client VDOM: `h(Descriptor, props)` carries a
     `defineComponent` descriptor, mount creates the child component instance,
     patch updates its props and patches its view (book ch. 11), destroy
     cleans up; keyed and non-keyed;
   - seed island state from the server-rendered state (see below);
   - `salt` delegation already works across the subtree; add card 0170's
     custom events/lifecycle for drag/focusin/scroll.
2. **Shared scope (provide/inject analog), interim.** For pages that must keep
   separate islands, a named context created at a root (e.g. keyed on
   `#admin-editor`) holding serializable UI state and subscriber islands; a
   transition sets shared fields and subscribers re-render/patch. SSR seeds it
   from a server-rendered JSON state attribute so first client render matches
   server HTML. More moving parts (subscription lifecycle, hydration seeding)
   than composition; use only where an island boundary must stay.

State seeding rule (needed for either shape): the rendered state that produced
the server HTML must be the island's initial state. Concretely, `init` reads
`props.state` (or a dedicated `data-insular-state`) when the invocation carries
explicit state, and the generate-time `state.initial` is the fallback; keep
the state out of user props or document the name reservation.

Server remains the source of truth for persistent data (selection, panel kind,
products, prices): interactions that change data return a `request`/`bridge`
effect and the returned fragment is swapped and re-rendered; client state and
variants cover presentation phases and optimistic feedback. That keeps the
matrix/snapshot model meaningful: `closing`, `busy`, `published`, dialog kinds
and reveal flags become `state` variants rendered deterministically by
`insular test`.

### Lifecycle, custom events, motion

- Card insular-0170 covers lifecycle (`onMount`/`onUpdate`/`onUnmount`) and
  custom delegated events (dragstart/over/drop/end, focusin, scroll, custom
  names). Those are the remaining hooks for `editor-behavior` (drag reorder,
  scroll restoration, global submit interception, `admin-editor:select`).
- Card insular-0169 covers enter/exit and FLIP motion declaratively. Layer 2's
  `closing` phase + `animationend` effect composes with it; do not add ad-hoc
  inline style/width animation to transitions.

## Studio Shil rewrite map

| Current imperative site | Declarative replacement |
|---|---|
| `catalog-title.tsx:29-46` hides rail panels, shows catalog panel, removes `--closing`, sets/focuses/selects input | Editor state `{ catalogPhase: "closed" \| "closing" \| "open" }`; catalog panel `class={[…, state.phase === "closing" && "…--closing"]} hidden={state.phase !== "open"}`; value `value={state.name}`; transition returns `{ state, effects: [focusOn("#catalog-name-input", { select: true })] }`; title button transition emits/requests `openCatalog` on the owner |
| `editor-behavior.tsx:210` `closeCatalogPanel` class add + 140 ms timer | `catalogPhase: "closing"` + `after(140, "catalogClosed")` (or `animationend`) guarded by phase; reduced-motion skips closing |
| `editor-behavior.tsx:150-208` `syncSidebar*` classes/hidden/aria/history | Sidebar open item as state; classes/hidden/aria derived in the sidebar template; `history` effect replaces `replaceState`; selection comes from props/URL |
| `editor-behavior.tsx:253` `syncSelection` + `swapTo` (`:137`) | Transition returns `request` effect (POST/GET with `X-Insular-Bridge`, swap `#admin-editor`, push history); success/failure transitions update busy/error state |
| `confirm-modal.tsx`, `details-panel.tsx:86-111`, `product-remove.tsx`, `image-delete.tsx` modal opening by DOM writes | Confirm dialog state `{ open, targetAction, subject }` owned where the modal renders; `hidden={!state.open}`, class from `closing`; opening sets action/name via state, props drive the form `action` and message; focus moves to confirm via `focusOn`; `after`/`animationend` closes |
| `details-panel.tsx`, `price-panel.tsx`, `image-upload.tsx`, `product-check.tsx`, `name-panel.tsx`, `catalog-panel.tsx`, `catalog-dialogs.tsx` `void submit(event)` fetch+innerHTML swap | Single `submitForm` request effect or declarative bridge form; error/success transitions set state |
| `editor-behavior.tsx:576,668` publish/PDF busy/published classes, label swap, width animation, polling | Phase state `idle \| busy \| published` (variants for snapshot); classes/labels/aria/disabled derived from state; width/label animation through card 0169 or CSS transitions; polling as `task` effect sending `published`/`failed`; hold with `after`; form `salt={{submit:"publish"}}` instead of document capture listener |
| `editor-behavior.tsx:464` `focusPendingInputs`, `clearFocusedRows`, `focusin` listener | `focusOn` effect on the transition that sets focus; focus class derived from state/active id |
| `editor-behavior.tsx:342,442` drag reorder + FLIP + persist order | Draggable rows declare attributes; drag/focus/custom events via card 0170; order in state; FLIP via card 0169; `request` effect persists and swaps |
| `admin-users-behavior.tsx` global click listener toggling input type, aria, label | Password component with state `{ revealed }`: `type={state.revealed ? "text" : "password"}`, `aria-pressed={state.revealed ? "true" : "false"}`, `aria-label` and label text derived; transition toggles `revealed` |
| `catalog-dialogs.tsx` `focusField` timeout + navigate | `focusOn` effect + `request` effect (dialog `hidden` is already declarative) |

Expected outcome: `editor-behavior.tsx` shrinks to the editor state machine and
its transitions; most of the 84 DOM-mutation sites disappear; the rest are
effect declarations.

## Proposed slices (cards)

1. **Binding parity and expression subset** (insular-0175): add ternary, array and
   object literals to `insular-core` expr and `expr.ts`; lower class arrays and
   maps on the server; extend `vdom` class normalization to maps; reject
   `style` objects; fix truthiness-risky examples in docs/tests; add a
   server/client parity test table (accepted/rejected forms, rendered HTML,
   VNode props, patch result). Update generated `runtime.d.ts`, README and
   docs. Acceptance: a component using `class` array/map with conditionals,
   `hidden`, `aria-*` strings, ternary text and derived locals renders the
   same attributes server-side and after client patch; fragments and child
   component lowering fixed or explicitly covered.
2. **Transition effects** (insular-0174): add the `Effect` union and runtime
   constructors; execute them in both mount paths; wire `after`,
   `animationend`, `focus`, `request` (reuse `bridge.ts`), `history`,
   `storage`, `emit`; document stale-timer guard pattern; tests for ordering,
   interruption, reduced motion and mount/unmount cleanup; keep runtime size
   budget green.
3. **Server state seeding for islands** (insular-0173): seed island init state from
   the explicit server-rendered state, not only `state.initial`; hydration
   parity test.
4. **Fragment VNodes** (insular-0172) and **composition in islands**
   (insular-0176): fragment VNode and component VNode
   mount/patch/destroy (book ch. 3–4, 11) so a parent island renders children
   with props/events; tests for keyed child lists and nested transitions.
5. **Lifecycle and custom events** (insular-0170) and **motion primitives**
   (insular-0169).
6. **Studio Shil migration** (studio_shil board, after 0172–0176 and 0170): convert the editor
   region to a single island/owner with shared state, rewrite transitions per
   the table, delete `editor-behavior.tsx`'s DOM sync code, add snapshot
   variants for closing/busy/published/dialog/revealed states, and browser
   tests at 375/768/1440 for the same interactions.

## Open decisions

- **Single template semantics vs dual renderers.** Recommend keeping the JS
  render client-side short term but adding a parity suite; consider generating
  the TSX island's client view from the lowered template (the build already
  emits `dist/islands/<name>.view.js` from it) so server Rust and client expr
  share one semantics. Decide before expanding the expression subset widely.
- **Composition vs shared scope** for studio_shil first: composition (one
  editor island) is cleaner Vue/Svelte but needs fragment/component VNodes;
  shared scope is smaller but adds subscriptions/hydration seeding.
- **Effect syntax**: literal objects vs imported constructors (or both);
  whether a transition's plain return stays `State` and only object returns
  carry effects.
- **`v-model`-like sugar** (`bind:value`) is deferred; `value` + an `input`
  transition is enough for the first slice.
- **Runtime size budget**: new modules (`effects`, class normalization) push
  past 41,984 B raw; decide tree-shaking per feature vs raising the budget.
- **Truthiness contract**: restrict the shared expression subset or route TSX
  client rendering through the Rust-matching evaluator.

## Non-goals

- Proxy/runes reactivity over SSR state; JS execution during SSR or build.
- Arbitrary `style` objects and inline layout in templates (tokens/CSS/motion
  instead).
- A full router: URL/server data changes stay bridge/request driven.
- Replacing salt in HTML templates; this proposal targets the TSX component
  model, with the expression rules kept compatible with salt/HTML islands.