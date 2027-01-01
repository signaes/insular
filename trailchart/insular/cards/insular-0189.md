+++
id = "insular-0189"
title = "Support @insular/components/ scoped imports in MDX"
state = "done"
owner = "pi"
attempts = 1
created = "2027-01-01T00:28:26Z"
+++

Support scoped component imports in .mdx files:

import Card from "@insular/components/card.html";

Scope:
- Resolve @insular/components/<path> specifiers in MDX import declarations against the site's components root (components/), independent of the .mdx file's location/depth, for .html, .svg, .tsx, .md, and .mdx targets (nested relative paths under components/ included).
- Works for MDX content pages and .mdx components imported from HTML/TSX/markdown (site build, precompiled markdown components, test runner, LSP), using the configured Aliases components_root (e.g. site config root/components, LSP load_aliases, test-runner root).
- Reject unknown/missing targets, unsupported extensions, named imports on non-TSX, parent traversal/absolute/backslash/quote/brace paths, and a missing configured components root with located file:line:col diagnostics (keep bare package specifier rejection).
- Keep relative imports working unchanged; generated lowered import links must resolve deterministically through the analyzer's components root (components('...') form) without leaking absolute paths.
- Docs: update crates/insular-cli/docs/markdown.md imports rules/examples and README MDX/import snippets.
- Tests: MDX import unit matrix for scoped html/svg/tsx/md/mdx + nested path + error matrix; site build coverage for content page and components/*.mdx importing @insular/components/...; LSP/test-runner path covered or verified via shared lowering.

Acceptance: tests pass, docs updated, ./scripts/check.sh green.

## Done evidence

Support @insular/components/ scoped MDX imports
