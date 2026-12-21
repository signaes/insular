+++
id = "insular-0101"
title = "Publish first public alpha release of insular to crates.io"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T09:07:59Z"
+++

After internal crates are published and version/tag are final, run cargo publish -p insular for 0.6.0-alpha.1 (dry-run first), verify crates.io API shows the release, and record release evidence in trailchart/PLAN. Requires crates.io credentials.

## Done evidence

Published insular 0.6.0-alpha.1 to crates.io after dry-run verification; crates.io API confirms insular, insular-core, and insular-macros 0.6.0-alpha.1. Updated README library dependency snippets and dependency audit to reflect the published alpha.
