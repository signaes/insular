+++
id = "insular-0149"
title = "Build-time JS runtime adapter for component evaluation (Node default, Deno supported)"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T20:45:28Z"
+++

Define the build-time evaluator contract for TSX components: a runtime-agnostic ESM entry plus the h() serializer, runtime auto-detection or explicit selection, pinned runtime versions, and an optional runner hook so insular build/test can evaluate render and transitions under Node or Deno without affecting the served runtime. Must support running the same compiled component under both and diffing output.

## Done evidence

Spike 004 validated: shared h serializer + ESM runner run under Node v26.12.1 and Deno 2.9.8 with byte-identical cells, auto/explicit/env runtime selection works, results record runtime versions.
