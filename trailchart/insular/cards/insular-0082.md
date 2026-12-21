+++
id = "insular-0082"
title = "Release: bump workspace version, commit, push, tag and push"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:28:25Z"
+++

After GLM review and any fixes, commit the migration, bump the workspace version to the next release (0.5.0 for the breaking mrk 0.11 / mrk-css 0.2 migration unless a different version is recorded), update internal dependency versions/Cargo.lock/PLAN release metadata, commit using repository convention, push main, create a new annotated/lightweight tag v<version> (never move/delete existing tags), and push the tag. Record commit hashes, tag, and push results.

## Done evidence

Released v0.5.0: migration commit 186eebe, release bump commit 7ce5342, annotated tag v0.5.0; pushed main and tag to origin (gitlab.com:insularui/insular.git). Working tree clean after card update.
