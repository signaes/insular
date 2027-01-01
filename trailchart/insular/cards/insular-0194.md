+++
id = "insular-0194"
title = "Implement types.ts Props sidecar for HTML components (finish insular-0155)"
state = "idle"
created = "2027-01-01T01:11:40Z"
+++

Card insular-0155 (types.ts sidecar for HTML component props) is marked done with only spike 013 evidence; production support is not implemented yet (no code reads or packages types.ts (or <name>.types.ts) as a Props sidecar).

Implement the validated optional types.ts sidecar end-to-end:
- Convention: flat component <name>.types.ts beside <name>.html, directory component <name>/types.ts exporting a type-only Props (no value imports/exports); absent sidecar keeps props permissive.
- Extract prop metadata (required/optional names, primitive/string-literal union types) with oxc at site load/check; reject value imports/exports or invalid Props shapes with located diagnostics.
- Use sidecar metadata for TSX import typing (semantic check/child props and editor declarations), opt-in template prop checking, fixture/test-runner validation, and packaged component metadata/lock/normalization.
- Update component package/add/clone/update/downgrade file handling to include the sidecar in versioned layouts/manifests and git fetches; update docs/distribution/components/README with a real working example (remove the planned caveat in distribution.md).
- Add unit/integration/CLI tests for sibling and directory sidecars, error cases, packaging and TSX/template/fixture behavior; ./scripts/check.sh green.
