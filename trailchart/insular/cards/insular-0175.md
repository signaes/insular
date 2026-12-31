+++
id = "insular-0175"
title = "Declarative binding expression parity: ternary, array/object literals and class normalization"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T14:58:58Z"
+++

TSX render expressions in attributes cannot express the bindings studio_shil needs: `lower_template` rejects `ConditionalExpression`, `ArrayExpression` (except all-string `class` arrays) and `ObjectExpression` with `TSX template error: unsupported template expression`, while `insular-core` expr has no ternary or array/object literals and `vdom.normalizeProps` only joins class arrays (no maps); a `style` object silently becomes `style="[object Object]"`. See research/tsx-declarative-bindings.md (Layer 1, slice 1).

Scope:
- Extend the Insular template expression language with conditional (`?:`) and array/object literal expressions in `crates/insular-core/src/expr` (tokens if needed, parser/precedence, AST incl. root identifiers, evaluator, tests), and mirror it in `crates/insular/js/runtime/src/expr.ts` for generated views. Preserve existing operator semantics and keep the truthiness caveat documented.
- Teach `lower_template` to lower those expressions in attribute values, render-local consts and template literals (including nested members), so `class`, `hidden`, `aria-*`, `data-*`, `value`, etc. accept native TSX expressions.
- Support class normalization on both sides including arrays of strings/conditionals/falsy entries and object maps `{ "name": cond }`, using Vue normalizeClass rules (strings kept, falsy dropped, object keeps truthy keys, nested arrays flattened), in `lower_template` and `vdom.normalizeProps`.
- Reject `style={{ … }}` at lowering with a clear source-located diagnostic instead of emitting `[object Object]`; document tokens/classes/motion instead (no arbitrary style objects).
- Add a server/client parity test table: accepted forms render the same attributes/VNode props/patch result, rejected forms report diagnostics; update docs (`crates/insular-cli/docs/components.md` TSX section, `plan/syntax-reference.md`) and generated types if needed.

Done when: TSX components using conditional class lists/maps, ternary attributes/text, `hidden` and aria string bindings build, render and patch identically on server and client; a `style` object is a diagnostic; tests cover the matrix; `./scripts/check.sh` is green.

## Done evidence

expr/expr.ts ternary + array/object literals; lower_template bindings/text/index locals + style object diagnostic; server/vdom/generated-view class normalization; parity tests (Rust binding_tests + runtime binding_parity_test); docs + PLAN §11; ./scripts/check.sh exit 0 with 100% lines/functions
