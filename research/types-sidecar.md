# Optional `types.ts` Props sidecar for HTML components

Card: insular-0194 (finishes the spike tracked by insular-0155).

## Decisions

- **Conventions.** A flat component `components/<name>.html` has a sibling
  `components/<name>.types.ts`. A directory component
  `components/<name>/<name>.html` (including versioned component roots and
  their `dist/v<version>/` directories, both recognized by `manifest.json` or a
  matching directory name) uses `components/<name>/types.ts`. A component is
  recognized as directory-shaped when its parent directory name equals its
  file stem or the parent contains `manifest.json`. Sidecars are strict: a
  directory component's sidecar is `types.ts`, a flat component's is
  `<name>.types.ts`.
- **Type-only module.** Sidecars may contain local type aliases/interfaces,
  `import type`, and type-only exports. Value imports, value exports, and
  runtime statements are rejected with `file:line:col` diagnostics. `Props`
  must be exported as an object type literal (`export type Props = { … }`) or
  a simple `export interface Props { … }` without extends or type parameters.
- **Metadata extraction.** `oxc_parser` parses the sidecar once at site load /
  check / test discovery. The schema is stored in `insular_core::template::
  analyze::Aliases` keyed by canonical component path so the core analyzer can
  check template invocations without adding a third-party dependency to
  `insular-core`. Checkable kinds are `string`, `number`, `boolean`, and
  string-literal unions; other TypeScript types remain declaration-only
  (`ComponentPropKind::Any`) while keeping the source type text for
  diagnostics. Complex types are permissive rather than rejected.
- **Template checking.** A present schema opts the component in; absent stays
  permissive. Attributes normalize kebab-case to snake_case before matching,
  forwarded attributes (`class`/`id`/`style`/`data-*`/`aria-*`) are skipped,
  missing required and unknown props are reported at the invocation, and static
  literal mismatches at the attribute name. Attributes containing `{{ … }}`
  are dynamic and never value-checked. Empty static strings are rejected for
  `string` props; boolean attributes accept bare/`true`/`false`; numbers must
  parse as finite numbers.
- **TSX interop.** The semantic pass resolves `.html`/`.svg` child imports
  through the same sidecar loader (flat/directory conventions) and checks
  missing, unknown, and literal value types for supplied JSX attributes.
  `write_authoring_types` also writes `<name>.d.html.ts` (or `d.svg.ts`) next to
  each valid sidecar component, importing `Props` from the sidecar, so editors
  type default HTML imports with `allowArbitraryExtensions`. Invalid sidecars
  are skipped there because `insular check` reports them separately.
- **Fixtures.** `insular test` validates fixture `props` against the
  component sidecar (required/unknown/primitive/string-literal checks) and
  collects every sidecar and fixture finding into one `PropValidation` error
  before rendering or writing snapshots.
- **Distribution.** `component package` validates the sidecar, copies it into
  `dist/v<version>/types.ts` (normalizing a flat `<name>.types.ts` source), and
  records its SHA-256 in the version manifest and component hash. `add`,
  `update`, and `downgrade` install/verify it because it is a manifest file;
  local-modification checks cover it. `clone` fetches root `types.ts` (or the
  legacy flat `<name>.types.ts`) and writes `types.ts` in the cloned directory
  component, including git sources.
- **Misplaced sidecars.** A sidecar file with no matching component is ignored;
  only sidecars resolved from a component file are parsed and reported.

## Verification

Unit tests cover the schema model, sidecar parsing/validation (all statement
and type shapes, located errors), alias lookup, template checks, TSX semantic
child props, authoring declarations, fixture validation, site check/build,
CLI component-tree check, LSP diagnostics, and package/add/clone/update/
downgrade/git paths. The full `./scripts/check.sh` gate runs under the shared
lock and in CI.