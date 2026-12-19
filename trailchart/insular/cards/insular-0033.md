+++
id = "insular-0033"
title = "Fix gallery index HTML structure and chrome accessibility findings (HTML-03 / HTML-06)"
state = "done"
owner = "gallery-css"
attempts = 1
created = "2026-12-18T18:03:12Z"
+++

Follow-up from insular-0016 a11y validation.

Reported gallery issues currently waived/excluded in js/e2e/tests/a11y.spec.ts:
- Gallery index emits unclosed `<section>` elements nested inside `<ul>` (malformed HTML; index currently skipped in validation).
- Gallery chrome contrast (#6c757d / #0d6efd on #f8f9fa) and the theme toolbar form without a submit button are excluded/waived as wrapper chrome.

Fix the gallery markup and chrome styling so the gallery index passes HTML validation and axe-core, remove the corresponding waivers/exclusions from a11y.spec.ts, and keep the responsive spec green.

Acceptance: gallery index is included in validation/a11y tests with no waivers for these findings.
