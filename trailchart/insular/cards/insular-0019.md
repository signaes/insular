+++
id = "insular-0019"
title = "Add reduced-motion, print stylesheet and dark-mode token checks (CSS-06 / CSS-07)"
state = "done"
owner = "css-tokens"
attempts = 1
created = "2026-12-18T17:08:44Z"
+++

CSS-06/CSS-07 require prefers-reduced-motion to disable non-essential motion, dark mode to be a token swap, and print rules in @media print with @page verified by exporting to PDF.

Evidence: no `prefers-reduced-motion`, `@media print` or `@page` rules exist in examples/**/*.css, and dark.css duplicates literals instead of swapping tokens.

Add the reduced-motion guard, a tested print stylesheet for the example site, and make dark mode a token swap. Verify print output by exporting to PDF and inspecting pages.

Acceptance: reduced-motion, dark-mode and print checks are covered by tests or documented verification.
