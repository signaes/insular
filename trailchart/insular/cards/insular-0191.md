+++
id = "insular-0191"
title = "Support @insular/content scoped imports in MDX and {{ content() }} import helper for HTML"
state = "idle"
created = "2027-01-01T01:03:03Z"
+++

Follow-up to insular-0189 (@insular/components/ scoped MDX imports).

Scope to evaluate and implement:
- MDX import declarations accept @insular/content/<path> resolved against the site's content/ root independent of the MDX file location, restricted to markdown/MDX content documents (.md/.mdx) — e.g. import Something from "@insular/content/something.md"; nested paths under content/ allowed.
- HTML import href helper {{ content('path.md') }} (mirroring {{ components('...') }}) for <link rel="insular-import" href="{{ content('...') }}"> in HTML pages/layouts/components/markdown raw HTML, resolving against the site content root; keep it an import helper (not a general expression function) unless a separate case needs eval support.
- Store content_root alongside components_root in Aliases (configured at Site load/config, LSP load_aliases, precompile/test-runner paths); allow safe-path validation, as= tag renames, precompiled markdown/MDX aliases, and located diagnostics for missing targets, unsupported extensions, traversal/absolute/invalid paths, and missing content root.
- Preserve existing relative imports, @insular/components imports, and bare package rejection.
- Update crates/insular-cli/docs/markdown.md import rules/examples and README; add unit/error matrix, site build, test-runner and LSP coverage.

Acceptance: tests/docs updated, ./scripts/check.sh green; durable decision row added if API shape settles.
