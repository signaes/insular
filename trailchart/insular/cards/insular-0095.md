+++
id = "insular-0095"
title = "Fix release metadata gaps"
state = "idle"
created = "2026-12-21T09:07:59Z"
+++

Audit all publishable crates (insular, insular-core, insular-macros) and workspace metadata: per-crate README.md and LICENSE files, readme/license/license-file fields, repository/homepage URLs (GitHub), documentation URLs, keywords/categories, MSRV consistency (PLAN vs Cargo rust-version 1.99.1), include/exclude so packages contain required files and omit dev-only node_modules. Verify cargo package --list and cargo publish --dry-run with local patches for unpublished internal crates.
