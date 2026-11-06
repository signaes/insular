/**
* Return `true` when `value` is a scope target object.
*/
function isScopeTarget(value) {
  return typeof value === "object" && value !== null && "_salt_scope" in value && typeof value._salt_scope.kind === "string";
}
/**
* Query the document for every selector and return a deduplicated list of
* matching elements in document order.
*/
export function queryTargets(selector) {
  const selectors = Array.isArray(selector) ? selector : [selector];
  const seen = new Set();
  const result = [];
  for (const s of selectors) {
    for (const el of document.querySelectorAll(s)) {
      if (!seen.has(el)) {
        seen.add(el);
        result.push(el);
      }
    }
  }
  return result;
}
/**
* Resolve a salt target to a list of elements.
*
* Handles:
* - `self` or omitted → the trigger element (`event.currentTarget`).
* - `document` → `document.body`.
* - Plain selectors and arrays of selectors.
* - Scope targets encoded as `{"_salt_scope": {"kind": "...", "selector": "..."}}`.
*
* Scope resolution uses the registry populated by the generated bundle at
* `globalThis.__insularScopeRegistry`.
*/
export function resolveTargets(target, event) {
  if (target === undefined || target === "self") {
    const el = event?.currentTarget;
    return el instanceof Element ? [el] : [];
  }
  if (target === "document") {
    return [document.body];
  }
  if (isScopeTarget(target)) {
    return resolveScope(target, event);
  }
  return queryTargets(target);
}
function resolveScope(target, event) {
  const registry = globalThis.__insularScopeRegistry;
  const resolver = registry?.[target._salt_scope.kind];
  if (!resolver || !event) {
    return [];
  }
  return resolver(target._salt_scope.selector, event);
}
