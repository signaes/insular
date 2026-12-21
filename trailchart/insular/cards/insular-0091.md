+++
id = "insular-0091"
title = "Fix insular crate packaging to include JS runtime/salt assets"
state = "in_progress"
owner = "opencode"
claimed_at = "2026-12-21T08:48:43Z"
attempts = 1
created = "2026-12-21T08:48:43Z"
+++

Fix the crates.io packaging blocker: crates/insular/build.rs and include_str! read js/runtime and js/salt outside crates/insular, so cargo package --list omits them and the packaged crate cannot build. Move/embed JS assets inside the crate (or generate them into the crate), update build.rs/source paths and tests, verify cargo package --list and cargo publish --dry-run --allow-dirty --locked -p insular (and workspace checks).
