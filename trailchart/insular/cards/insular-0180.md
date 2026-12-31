+++
id = "insular-0180"
title = "Close TSX binding expression edge cases"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T19:34:22Z"
+++

Follow-ups from the GLM review of insular-0175 (non-blocking notes):
- The `style` object guard only rejects a direct object literal (`style={{ x: 1 }}`); `style={cond ? { x: 1 } : null}` lowers to a compact JSON style attribute. Reject any style expression whose lowered value can be an object (ternary/array/nested) with a located diagnostic, or handle it explicitly; add tests.
- `}}`/`{{` inside string literals emitted by `lower_expression`/`single_quoted` can terminate the re-emitted `{{ … }}` interpolation early; escape braces or extend the parser/template syntax and test strings containing braces inside ternary/array/object expressions.
- Object-valued non-class attributes have a key-order parity gap: server BTreeMap sorts keys while client JS preserves source order, so `data-config={{ z: 1, a: 2 }}` can serialize differently. Canonicalize client serialization for plain object attribute props (sorted keys) or restrict/diagnose; add server/client parity tests.
- `js_key` emits identifier-shaped keys unquoted, so a `__proto__` class-map key sets the prototype instead of an own property in generated client views; emit a safe/computed key and test.
- `{cond && false}` text child renders "false" on the client but empty on the server (pre-existing asymmetry); align lowering/client handling or document the restriction with a test.
- Remove the duplicate `dynamic_class` assertion in `crates/insular/src/site/tsx/tests.rs`.

Acceptance: server/client parity tables cover every changed shape; docs/syntax reference updated; `./scripts/check.sh` green.

## Done evidence

Recursive style collection guard; brace-aware interpolation scanner; client sorted JSON attr serialization and false-child dropping; computed __proto__ view keys; server/client parity tests updated; ./scripts/check.sh green (runtime 37178 B raw/14843 B gzip, usage caps 27/36 KiB raw)
