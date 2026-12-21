+++
id = "insular-0111"
title = "Embed docs assets inside insular-cli crate for packaging"
state = "in_progress"
owner = "opencode"
claimed_at = "2026-12-21T11:44:02Z"
attempts = 1
created = "2026-12-21T11:44:02Z"
+++

cargo publish --dry-run -p insular-cli failed because src/docs_cmd/topics.rs uses include_str! pointing to ../../../../docs/*.md outside the crate. Move/copy the embedded docs into crates/insular-cli (or otherwise include them inside the package), update include_str! paths, ensure cargo package --list includes them, run full gate, then finish publishing insular-cli 0.6.0-alpha.1 under insular-0110.
