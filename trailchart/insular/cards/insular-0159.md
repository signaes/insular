+++
id = "insular-0159"
title = "Wire TSX components into Insular build and test discovery"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T21:53:49Z"
+++

Discover .tsx components and TSX <link rel=insular-import> targets in the site build/test pipeline; lower via site::tsx; compile generated HTML component templates, island adapters/bundles, descriptor manifests, salt/bridge usage and asset manifest entries; add typed diagnostics and fixtures/matrix/snapshot integration.

## Done evidence

TSX components wired across build/check/test: .tsx discovery and artifact compilation (js/html/island bundles/runtime modules), manifest usage metadata, typed diagnostics, fixtures and state-variant snapshots, rel=insular-import .tsx resolution through precompiled alias templates, and TSX island module generation with page script injection; 510 Rust and 430 runtime tests pass, clippy and size gates clean.
