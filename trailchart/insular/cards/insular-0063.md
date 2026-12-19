+++
id = "insular-0063"
title = "M5 Fix check-css.mjs gaps and verify print styles"
state = "done"
owner = "fix-css"
attempts = 1
created = "2026-12-19T09:32:29Z"
+++

Review finding M5. scripts/check-css.mjs regexes at :57-58 and :67-68 require a `;`, so the last declaration of every block is unchecked; COLOR_KEYWORD (:92-93) covers only 13 color names; missing token pairs are skipped via continue at :276-278; GALLERY_CSS in crates/insular-cli/src/gallery/styles.rs is outside the checker; @media print/reduced-motion are presence-only.

Tasks:
- Fix declaration regexes to allow `;` or end-of-block (`}`), broaden color keywords, and make missing token pairs explicit per-project waivers rather than silent skips.
- Cover gallery CSS (extract/check or add Rust/test assertions) and add a print-media e2e check (e.g. Playwright emulateMedia('print') / PDF) or document manual verification in docs/checks.md (coordinate; do not edit docs/checks.md if docs subagent is editing it — report the note).
- Fix `var()` inside `@page` margins that won't resolve in Chromium: crates/insular-cli/src/gallery/styles.rs:255-257 and examples/site/static/style.css:79 (use literal values supported in print).
- Ensure `node scripts/check-css.mjs` and relevant e2e tests pass; do not weaken existing checks.
