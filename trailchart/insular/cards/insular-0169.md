+++
id = "insular-0169"
title = "First-class declarative animations with built-in motion components"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-30T15:09:07Z"
+++

Goal: add first-class, declarative animation support to Insular as built-in components that can be imported and used from both HTML templates and TSX components. Primary design reference: Motion (https://motion.dev, formerly Framer Motion) — small expressive APIs, springs, gestures, scroll-linked effects, layout animations and exit animations, with hardware acceleration and a small default runtime.

Design direction:
- Built-in motion primitives shipped by Insular itself (available through a documented built-in import namespace, e.g. motion-* components and/or a generic motion component with an as target; final naming to be decided), usable in .html component/page templates and imported/typed in .tsx components. They should require no npm package or node_modules import, matching the Rust/Insular-only TSX direction.
- Declarative motion props rather than imperative scripts: animate/to values, initial, exit, variants, transition (duration, easing, spring stiffness/damping/mass, delay, stagger), whileHover/whileTap/whileFocus/whileDrag, drag + momentum, scroll-linked progress, and layout/shared-layout transitions (FLIP) where practical.
- Respect the existing Insular architecture: server-rendered deterministic HTML, progressive enhancement (content readable/usable with animation disabled or JS absent), prefers-reduced-motion support, no layout shift/flash on hydration, transformations/opacity on the compositor where possible, browser Web Animations API/CSS/ScrollTimeline when available, and a small tree-shaken embedded runtime that fits the existing JS runtime/salt size and purity rules.
- Integrate with island/TSX transition state: enter animations on mount, exit animations before unmount/patch, layout animations for reordered lists (connects to card insular-0161's FLIP discussion), and animation state available to the generated components manifest/snapshots and typing.
- Tree-shake per feature like salt: pages that do not use motion ship no motion runtime; each feature (springs, gestures, drag, layout, scroll, presence) loads only when referenced.
- Keep HTML and TSX surfaces semantically equivalent (same props/behavior, TSX types generated from the runtime declarations), and document the component API, performance guidance, browser support, accessibility/reduced-motion behavior and bundle budgets in README/docs.

Open decisions to settle in a design note/spike before implementation:
- Component surface: dedicated tags per element (motion-div, motion-img, ...) vs one generic motion component with as=/tag selection vs both; naming rules for HTML tags/TSX components.
- Where builtins live and how they are imported in HTML (components() helper/alias) and TSX (typed import from @insular/runtime or generated declaration).
- Runtime engine scope: CSS keyframes/WAAPI first vs a small JS spring/timeline driver; layout/FLIP and drag measurement; SSR initial style generation; exit/unmount integration with island patching.
- How motion interacts with salt/bridge/insular:render swaps and with TSX state transitions; avoiding duplicate runtime/features.

Acceptance (phased):
1. A motion runtime module and built-in component(s) render deterministic SSR markup, animate declaratively in the browser, honor reduced motion, and are covered by JS unit tests and site/gallery fixtures without exceeding size budgets.
2. The same motion component works from an HTML template and a TSX component (including an island with state transitions), with generated TSX types and documentation.
3. Supports at least tween+spring transitions, gesture (hover/press/tap) and enter/exit; scroll-linked and layout/FLIP follow as documented slices with tests. Pages without motion features emit no motion JS.

## Done evidence

Implemented generic <motion as>/<Motion> built-in import insular:motion, deterministic SSR config/initial style, standalone tree-shaken motion-<hash>.js (tween/spring/gesture/presence), TSX lowering/types/manifest usage, island exit patching, gallery motion-card fixture/e2e; JS runtime 581 tests + 28 motion tests, Rust coverage 100% lines/functions, ./scripts/check.sh exit 0 (115 e2e passed), runtime 61170B/18972B gzip within 60/20KiB budget and motion modules 20958B/6811B gzip within 24/8KiB budget
