+++
id = "insular-0163"
title = "Support imported child components and fragments in TSX templates"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-30T08:58:23Z"
+++

TSX template lowering rejects JSX fragments, uppercase component tags, and HTML component imports, so a TSX component cannot reproduce markup composed from existing HTML child components or return sibling roots. Extend lowering to accept fragment roots and nested fragments, map default-imported relative .html/.tsx components to lowercase Insular tags with generated link rel=insular-import entries, and support template-literal attribute/child expressions (including ?? and simple paths). Add tests covering fragments, imported HTML components, .tsx child manifests, and template literals without naming any app.

## Done evidence

TSX template lowering now accepts fragment roots/nested fragments, maps default-imported relative .html/.tsx child components to lowercase Insular tags with generated insular-import links, supports template-literal attribute/child expressions, and strips .tsx when computing sibling component asset stems. Added tests for fragments, imported HTML/TSX children, template literals, missing/unreadable/invalid imports and asset stems; targeted tests pass.
