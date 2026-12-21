+++
id = "insular-0107"
title = "Evaluate publishing insular-cli, insular-email, and insular-lsp"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T09:19:20Z"
+++

These crates are currently publish = false. After the alpha, evaluate whether to publish the CLI binary, email crate, and LSP binary to crates.io, including metadata, feature packaging, install docs, and release order; either publish them or record the decision to keep them private.

## Done evidence

Decision: publish insular-cli, insular-email, and insular-lsp at 0.6.0-alpha.1 to reserve crates.io names and make them installable; metadata added and full gate passed. Actual publication tracked in insular-0110.
