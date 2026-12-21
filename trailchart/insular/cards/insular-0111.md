+++
id = "insular-0111"
title = "Embed docs assets inside insular-cli crate for packaging"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T11:44:02Z"
+++

cargo publish --dry-run -p insular-cli failed because src/docs_cmd/topics.rs uses include_str! pointing to ../../../../docs/*.md outside the crate. Move/copy the embedded docs into crates/insular-cli (or otherwise include them inside the package), update include_str! paths, ensure cargo package --list includes them, run full gate, then finish publishing insular-cli 0.6.0-alpha.1 under insular-0110.

## Done evidence

Moved docs/ to crates/insular-cli/docs, updated CLI include_str! paths, crate/root README links, PLAN reference, and dependency audit. cargo package --list includes all 15 docs files; cargo publish --dry-run passed; full scripts/check.sh exit 0; committed 9bc5fbe.
