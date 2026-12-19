+++
id = "insular-0034"
title = "Verify and refresh insular test examples/gallery snapshots"
state = "done"
owner = "html-a11y"
attempts = 1
created = "2026-12-18T18:03:12Z"
+++

Follow-up from insular-0016: `insular test examples/gallery` snapshots were not refreshed; pre-existing snapshot mismatches from concurrent renderer changes exist.

Run `insular test examples/gallery` after the current Rust/CSS/HTML work settles, inspect every mismatch, fix real regressions or refresh snapshots if the output change is intended, and report the result. Keep the workspace check green.

Acceptance: `insular test examples/gallery` passes or every remaining mismatch is explained and tracked.
