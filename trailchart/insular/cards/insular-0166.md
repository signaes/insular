+++
id = "insular-0166"
title = "Generate TSX authoring types for @insular/runtime imports"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-30T14:19:02Z"
+++

Emit .insular/runtime.d.ts and .insular/components.d.ts from insular check/build and create a tsconfig.json path mapping when absent, so TSX components can import state and defineComponent from @insular/runtime with editor-visible types; document in components guide.

## Done evidence

Generated .insular runtime/components declarations and tsconfig path mapping in check/build, tested, documented; check.sh green.
