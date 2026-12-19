+++
id = "insular-0065"
title = "L2 Harden add install paths and fetch size limits"
state = "done"
owner = "fix-cli"
attempts = 1
created = "2026-12-19T09:32:30Z"
+++

Review low finding L2 (pre-existing, preserved by split):
- crates/insular-cli/src/add/install.rs:71 joins manifest-supplied file_name into target path with no traversal/absolute check (add/manifest.rs). Reject absolute/.. paths and add tests.
- crates/insular-cli/src/add/fetch.rs:99-108,159-167 reads HTTP responses unbounded. Add a reasonable bounded read with a clear error and tests (use local test server/fake if existing patterns allow; no network).
Verify cargo fmt/clippy/test workspace green.
