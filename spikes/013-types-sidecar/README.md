# 013: Optional types.ts sidecar for HTML component props (card 0155)

## Question

Can an HTML component opt into a type-only sidecar declaring its props and use it for TSX import typing, opt-in template prop checking, fixture validation and build metadata?

## Convention tested

- `components/type-tag.html` + `components/type-tag.types.ts` exporting `Props`:
  ```ts
  export type Props = { label: string; tone?: "neutral" | "accent" };
  ```
- Absent sidecar = props remain permissive; present sidecar = contract for tooling.

## What the spike validates

1. **Prop metadata extraction (oxc)**: `spike-oxc-lower --props-metadata components/type-tag.types.ts` parses the `Props` type literal with oxc AST and emits `{ name, optional, type }` JSON (label required string, tone optional union).
2. **TSX import typing**: generated `components/type-tag.d.html.ts` (declaration beside the HTML file, `allowArbitraryExtensions: true`) types the default import from `./type-tag.html`; `tsrs_cli` accepts `<TypeTag label="Novo" tone="accent" />` in `components/badge.tsx` and rejects `type-negatives/BadProps.tsx` (`label={123}`, `tone="loud"`).
3. **Fixture validation**: `scripts/check-fixture.mjs` accepts good presets and rejects missing required, unknown props and invalid literal-union values.
4. **Opt-in template prop checking**: `scripts/check-template.mjs` scans `<type-tag>` usages in HTML templates against metadata; `parent-good.html` passes; `parent-bad-missing.html`, `parent-bad-unknown.html`, `parent-bad-tone.html` are rejected with missing/unknown/union diagnostics (attributes containing `{{ }}`/`{` are treated as dynamic).
5. **HTML rendering unchanged**: `spike-interop render-html components/parent-good.html` renders the component with props (`data-tone="accent"`, `>Novo<`).

Run: `TSRS_BIN=/path/to/tsrs ./run.sh` (builds spikes 003 and 007 helper binaries).

## Verdict: VALIDATED

All checks pass, including:
```
PASS oxc extracted props metadata from type-tag.types.ts
PASS fixture validation accepts good presets and rejects missing/unknown/bad-union props
PASS template prop checking accepts valid usage and rejects missing/unknown/union values
PASS HTML template renders the component with declared props
PASS tsrs accepts <TypeTag label="Novo" tone="accent" /> through the sidecar declaration
PASS tsrs rejects invalid <TypeTag label={123} tone="loud" /> via the sidecar types
```

## Limits / next
- Sidecars in the spike are type-only by convention; a production check should reject value imports/exports in `*.types.ts`.
- Template/fixture checking uses a lightweight HTML/attribute scanner in the spike; production should integrate the prop metadata into Insular's Rust template analyzer and fixture/test runner, with diagnostics first in check/test mode.
- Supported metadata types in the spike: required/optional names, primitive string/boolean checks and string literal unions; complex/mapped TS types fall back to declaration-only typing.
- Folder components (`counter/counter.html` + `counter/types.ts`) and wildcard declaration generation for multiple `.html` imports are planned conventions; the spike validates the sibling `name.types.ts` + `.d.html.ts` path.
