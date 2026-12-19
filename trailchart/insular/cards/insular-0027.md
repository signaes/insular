+++
id = "insular-0027"
title = "Move embedded GALLERY_CSS to OKLCH tokens and remove duplicate dark rules (CSS-01 / CSS-03 / CSS-06)"
state = "done"
owner = "gallery-css"
attempts = 1
created = "2026-12-18T17:34:46Z"
+++

Follow-up from insular-0018/0019: the Rust-embedded `GALLERY_CSS` in crates/insular-cli/src/gallery.rs still contains raw hex values and its own dark-mode duplicate instead of shared tokens.

Move gallery CSS to OKLCH tokens and a token swap for dark mode, matching the example CSS work in insular-0018/0019. Keep gallery pages accessible and responsive (see insular-0023).

Acceptance: no raw hex or duplicated dark-mode rules remain in GALLERY_CSS; gallery styling resolves tokens correctly.
