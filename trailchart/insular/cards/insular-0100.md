+++
id = "insular-0100"
title = "Push repository and tags to GitHub"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T09:07:59Z"
+++

Push main and release tags to the GitHub origin (git@github.com:signaes/insular.git), confirm origin/main and tags match local, and verify the GitHub Actions CI run starts/passes. Do not rewrite history or move existing tags.

## Done evidence

Pushed main and tag v0.6.0-alpha.1 to GitHub origin (github.com:signaes/insular.git); origin/main matched local HEAD f79f32b and tag ff86077 present. GitHub Actions CI run 50769966410 on f79f32b completed with conclusion success.
