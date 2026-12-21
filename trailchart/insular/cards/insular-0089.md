+++
id = "insular-0089"
title = "Switch mrk-components to crates.io 0.1.0 and remove final sibling patch"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T08:40:57Z"
+++

mrk-components 0.1.0 is published on crates.io (depends mrk ^0.11.1). Update workspace dependency from path ../mrk-components 0.0.1 to crates.io 0.1.0, remove the last [patch.crates-io] entry, update Cargo.lock, verify full gate, and update PLAN/docs/research dependency status.

## Done evidence

Switched mrk-components from path ../mrk-components 0.0.1 to crates.io 0.1.0; removed final [patch.crates-io] entry; Cargo.lock updated and cargo tree -i mrk-components confirms registry resolution. Updated PLAN/docs/checks/research dependency status; full scripts/check.sh exit 0.
