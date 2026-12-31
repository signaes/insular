+++
id = "insular-0157"
title = "MDX interop: import Insular components into MDX and MDX/MD into components"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-29T21:45:27Z"
+++

Support MDX authoring and interop across both component models: MDX pages/documents can import and render Insular components (TSX components and HTML components, passing typed props); Insular components (TSX and HTML) can import MDX and MD files as content/components with props and component overrides/slots. Define resolution/build rules (frontmatter, component mapping, expressions, escaping/sanitization, deterministic rendering and matrix/snapshot integration), CLI/compiler wiring, and tests for both directions, including TypeScript typing via tsrs where applicable.

## Done evidence

MDX pages and MD/МDX component interop across site build, TSX/HTML imports, test runner and LSP; all new tests, 100% lines/functions, full ./scripts/check.sh exit 0
