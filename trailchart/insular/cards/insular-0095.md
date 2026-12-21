+++
id = "insular-0095"
title = "Fix release metadata gaps"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T09:07:59Z"
+++

Audit all publishable crates (insular, insular-core, insular-macros) and workspace metadata: per-crate README.md and LICENSE files, readme/license/license-file fields, repository/homepage URLs (GitHub), documentation URLs, keywords/categories, MSRV consistency (PLAN vs Cargo rust-version 1.99.1), include/exclude so packages contain required files and omit dev-only node_modules. Verify cargo package --list and cargo publish --dry-run with local patches for unpublished internal crates.

## Done evidence

Added per-crate README.md and LICENSE-MIT to insular, insular-core, insular-macros; added readme/documentation metadata and excluded repo-only insular tests from package. Moved macro entry integration test from insular-macros to crates/insular/tests/macros_entry.rs and removed insular dev-dependency from insular-macros to break publish cycle. Updated PLAN MSRV to 1.99.1 and decision 155. cargo publish --dry-run with local patches passes for insular-macros and insular; package lists include README/LICENSE.
