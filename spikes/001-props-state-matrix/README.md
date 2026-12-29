# 001: props x state matrix from the real component source

## Question

Given a real Insular component whose state is an explicit prop, can we render one static HTML file per props x state combination through Insular's own renderer (not hand-written fixture HTML), deterministically and inspectable as a gallery?

## Approach

A throwaway site with one component (`components/status-row.html`, a sidebar-tree item whose open state is `state.open`), a `matrix.json` declaring two state variants (`collapsed`, `expanded`) and two prop fixtures (`default`, `empty`), and `scripts/generate.py` writing one `.test.json` per cell. `insular test` renders each fixture through the real template interpreter and writes `.snapshot.html`; `scripts/gallery.py` turns the snapshots into `out/index.html`. `run.sh` regenerates, verifies, builds the gallery and asserts on the real output plus byte determinism.

Run: `./run.sh` (uses `../../target/debug/insular`).

## Findings

- Insular's existing `insular test` fixture/snapshot path is already the props matrix renderer: fixtures live under `<components-dir>/tests/<component>/<name>.test.json` with `{ "props": {...}, "js": false }`, and snapshots are written next to them as `.snapshot.html`. It renders the real component template with concrete props and writes deterministic markup (verified byte-identical across reruns).
- State must be passed as an explicit prop (`"state": {"open": true}`) and read in the template (`state.open`); the template engine has no ternary operator (`{{ a ? x : y }}` renders literally), so state-derived classes/attributes need `&&`/`||` expressions (`{{ state.open && 'tree-item--open' || 'tree-item--closed' }}`, `aria-expanded="{{ state.open && 'true' || 'false' }}"`). That is the main authoring friction a TSX/typed-state model should remove.
- Boolean attribute interpolation is not a string cast: `aria-expanded="{{ state.open }}"` renders a bare attribute when true and omits it when false. Use strings for aria values.
- Nothing generated the component directory/tests/fixture list from a matrix spec yet; this spike's `generate.py` does the enumeration, and the existing runner handles rendering and snapshots.

## Verdict: VALIDATED

### What worked
- 4 cells (2 fixtures x 2 states) rendered from the real component template with concrete `state` values; collapsed/expanded classes, `aria-expanded`, leaf lists and empty fixture all assert correctly in `run.sh`.
- Output is deterministic (`insular test --verify` passes and snapshot hashes are byte identical on regeneration).
- Gallery (`out/index.html`) shows markup and live rendering per cell.

### What didn't
- Template expressions lack ternary; derived class lists need `&&`/`||` chains. State must be threaded as a prop rather than a first-class component argument.
- No TSX/type checking of state unions yet; matrix enumeration lives in a JSON sidecar plus script.

### Recommendation for the real build
- Reuse `insular test` as the matrix renderer; add a state-union declaration that generates fixtures automatically, a typed expression layer (or precomputed derived fields) instead of ternary-less interpolation, and an index gallery built from the snapshots. Pilot this on a real studio_shil component after the TSX model lands.

## Four requirements validated on the spike

1. **State is an explicit render input** — `state` is a prop object (`{ "open": true/false }`), read as `state.open` in the template; cells differ only by that value and the snapshot classes/aria change accordingly. The proposed API is `state: { initial, variants }`, where `variants` is typed against the declared state union, every variant kind must have an entry (compile-time check in `StatusRow.tsx`), `initial` must appear in it, and unbounded payloads carry representative samples.
2. **Deterministic, side-effect-free output** — `run.sh` regenerates snapshots, `insular test --verify` passes, and SHA-256 of all snapshots is byte-identical across reruns.
3. **Standalone cells with relative assets** — `gallery.py` writes one full HTML document per cell under `out/cells/` linking `../styles.css`; the harness asserts every page exists and references the shared stylesheet.
4. **Fixtures next to the component + full state coverage** — fixtures live under `components/tests/status-row/`; the generator asserts the rendered cell set equals the declared state variants x fixtures and fails on missing coverage.

See `StatusRow.tsx` for an illustrative TSX authoring shape (typed props + state union + named transitions + `render(props, state)`).
