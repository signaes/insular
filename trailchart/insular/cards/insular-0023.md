+++
id = "insular-0023"
title = "Fix gallery responsive overflow and add viewport meta (HTML-01 / HTML-04)"
state = "done"
owner = "gallery-css"
attempts = 1
created = "2026-12-18T17:23:51Z"
+++

Follow-up from insular-0017 verification.

Gallery generated pages (crates/insular-cli/src/gallery.rs) have no `<meta name="viewport">` on the gallery index or component pages, and component pages overflow horizontally at 375px because the header `<h1>` contains a long component path that does not wrap. Measured document.scrollWidth 560, 536 and 389 against viewport 375 on shadcn card, counter and avatar pages.

Add the viewport meta to gallery pages and fix the header overflow (e.g. `overflow-wrap: anywhere` in GALLERY_CSS/header markup), then include gallery pages in js/e2e/tests/responsive.spec.ts at 375/768/1440.

Acceptance: gallery pages pass the responsive assertions at all three widths.
