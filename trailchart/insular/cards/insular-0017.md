+++
id = "insular-0017"
title = "Test responsive layouts at 375/768/1440 and add missing viewport meta (HTML-01 / HTML-04)"
state = "done"
owner = "html-responsive"
attempts = 1
created = "2026-12-18T17:08:44Z"
+++

HTML-01/HTML-04 require viewport meta on every page and checks at 375, 768 and 1440 for horizontal scroll, overflow past the viewport, overflowing images and column collapse.

Evidence: examples/site/layouts/base.html has no `<meta name="viewport">`; no test or script in the repo checks 375/768/1440 widths.

Add the viewport meta to every layout/scaffold (including CLI-generated sites), then add Playwright assertions at 375/768/1440 for the rendered example pages: no horizontal scroll, no element wider than the viewport, images contained, multi-column bands collapse to one column at the breakpoint. Fix layout findings in the example components.

Acceptance: the width checks run in the e2e suite and pass at all three widths.
