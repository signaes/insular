+++
id = "insular-0155"
title = "Optional types.ts sidecar for HTML component props"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T21:40:23Z"
+++

Allow an HTML component to declare its props with an optional type-only sidecar (components/name.types.ts beside name.html, or components/name/types.ts for folder components) exporting Props. When present, extract prop metadata (name, required/optional, simple type/union) with oxc at build/check time and use it for: TSX import typing/declarations, opt-in template prop checking (unknown/missing/literal-union attributes), fixture validation and matrix manifests. Absent sidecar keeps props permissive for existing components; sidecars are type-only (no value imports/exports). Validated by spike 013.

## Done evidence

Spike 013 validated: types.ts sidecar metadata via oxc, TSX import prop typing via tsrs accept/reject, fixture and template validation, HTML render intact.
