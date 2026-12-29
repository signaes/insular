# 012: Pilot — standalone bookmark/tag manager page (card 0147)

A small standalone bookmark manager built with the experimental TSX component model (no existing catalog/admin editor coupling).

## Features

- **Tag sidebar tree**: open/collapse (`toggleTag`), select/filter (`selectTag`), selected/open states, per-tag link counts and nested bookmark leaves.
- **Bookmark list**: resolved bookmark rows with tag chip, edit/remove actions; filtered by selected tag; edits and deletions reflected in place.
- **Inline edit panel** (right rail): `startEdit`, `editLabel`/`editUrl` input transitions, `saveEdit` validation (non-empty label + `http(s)://` URL) with inline `role="alert"` error, `cancelEdit`; valid saves update the bookmark.
- **Delete confirmation modal**: `requestDelete`, `cancelDelete`, `confirmDelete`.
- **Model**: `BookmarkManager.tsx` — typed `Props`/`ManagerState` union (idle/editing/deleting), `state<ManagerState>()({ initial, variants })` with 4 representative variants, 9 named transitions in `satisfies Transitions<Props, ManagerState>`, pure `render`.

## Build & pipeline

`scripts/build-pilot.mjs` runs oxc lowering, import/purity/lint checks (`spike-oxc-lower`), optional `tsrs` type check, generates static HTML initial markup from the real component render (`fixtures/default.json`), bundles the client island via Rolldown (hashed `assets/app-<sha16>.js`, sourcemap), copies CSS, and writes `out/manifest.json` with asset hashes and metrics.

Client island (`client/main.js`) mounts the descriptor, renders with the shared `h()` serializer and dispatches delegated `data-insular-salt-*` events to named transitions (skipping re-render while typing inputs).

Run: `./run.sh`; serve `out/` with `python3 -m http.server 4173 --directory out`.

## Verification

- `run.sh` checks: lowering/imports/purity/lint PASS; tsrs type check (with `TSRS_BIN`); static page markup; transition simulation assertions (toggle/select/edit validation/save/delete modal/cancel/confirm); deterministic asset; state variants.
- Browser-verified with Playwright/browser automation against the built page: initial list `b1,b4`; select Dev filters to `b2`; edit panel opens; invalid URL shows `Informe um rótulo e uma URL http(s).`; saving `Figma Design` / `https://figma.com/design` updates row in place; remove modal opens, cancel keeps `b1`, confirm removes it (count drops to `1 links`).

## Metrics (this pilot)

| Metric | TSX pilot | Handwritten baseline |
|---|---|---|
| Source lines | 322 (`BookmarkManager.tsx`) | 48 (`baseline/handwritten.js`) |
| Minified island JS | 8893 bytes | 3912 bytes |
| Transitions | 9 named, typed | implicit branches |

The handwritten baseline is smaller for this single page; the component model cost is the generic client runtime/serializer, offset by typed state/transitions, validated render contract, matrix/testability and shared model—measure again once multiple pages/components share the runtime.

## Limits / next
- Client runtime is a PILOT implementation (full innerHTML re-render; cursor preservation only by skipping input re-render) — not the final Insular island runtime.
- Matrix generator (card 0146) can consume this component via fixture file + variants.
- Fragment swaps/salt server actions were not needed for this local-only page; pilot uses client island transitions only.
