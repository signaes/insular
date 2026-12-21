+++
id = "insular-0104"
title = "Publish TypeScript packages @insular/runtime and @insular/salt to npm"
state = "idle"
created = "2026-12-21T09:19:20Z"
+++

Follow the npm publishing research with the current layout (packages now live under crates/insular/js/runtime and crates/insular/js/salt) and GitHub origin (github.com/signaes/insular). Decide npm scope ownership, add package metadata (license, repository.directory, homepage, bugs, files/exports), create GitHub Actions trusted-publishing/provenance workflow for tags runtime-vX.Y.Z and salt-vX.Y.Z, verify npm pack/check-size and publish first alpha/0.1.0 releases. Do not implement until scheduled.
