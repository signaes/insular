+++
id = "insular-0193"
title = "Author insular-email components and emails in TSX"
state = "idle"
created = "2027-01-01T01:03:03Z"
+++

Extend insular-email so components and email templates can be authored in TSX, in addition to the current HTML email templates.

Current state: insular-email renders .html templates/components with built-in email-* components, inline-style/table markup, boilerplate wrapper, sanitization (strips islands/salt/bridge/data-insular-*), Rust EmailTemplate API and insular email render CLI.

Scope:
- Decide and implement TSX support for email components/templates: reuse the existing TSX lowering/evaluator/typecheck with an email-safe subset (reject controls, arbitrary widgets/scripts, and unsupported web-only features with located diagnostics), allow importing built-in email-* components and local email components, and support email-specific props/slots/conditionals/lists.
- Wire EmailTemplate::load/render and insular email render (and any email api/CLI) to accept .tsx email documents/components, or a TSX entry helper; keep HTML behavior and email client-safe sanitization (no islands/salt/bridge/runtime attributes) unchanged.
- Reuse existing insular-email dependencies (insular site/tsx pipeline is already a dependency; avoid new crates); add authoring types/editor support if applicable; update docs (crates/insular-cli/docs/email.md, README/components docs) and add snapshot/unit/CLI tests.

Acceptance: TSX email components/templates render safely and deterministically with diagnostics, tests/docs updated, ./scripts/check.sh green.
