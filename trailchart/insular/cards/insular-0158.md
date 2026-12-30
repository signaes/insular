+++
id = "insular-0158"
title = "Allow importing JSON data into Insular TSX and HTML components"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T21:45:27Z"
+++

Enable components (TSX and HTML) to import JSON files as typed/structured data at build time: resolve relative JSON imports in the oxc lowerer/runtime adapter for TSX, and expose a JSON import/include mechanism to HTML templates/components with build-time validation and deterministic rendering. Define typing/declaration generation for TSX, fixture/matrix behavior, import boundary and deterministic rules, error diagnostics for invalid JSON, and tests covering relative paths, nested data access and build output.

## Done evidence

JSON data imports implemented: TSX lowerer inlines default/named/namespace/side-effect relative JSON imports with validation and diagnostics; template lowering resolves JSON values and nested paths; HTML templates expose json(path, key) with root resolution, caching and missing/invalid diagnostics; components.json records import literal types; fixture snapshots and build tests cover nested access and errors; 520 lib tests pass and clippy is clean.
