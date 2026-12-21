/** Salt target resolution. @module */
import { isObject } from "./core.js";
function isScopeTarget(value) {
  return isObject(value) && isObject(value._salt_scope) && typeof value._salt_scope.kind === "string";
}
/** Query deduplicated selector matches. */
export function queryTargets(selector) {
  const selectors = Array.isArray(selector) ? selector : [selector];
  const seen = new Set();
  const result = [];
  for (const s of selectors) {
    if (typeof s !== "string") {
      console.error(`insular: target selector must be a string: ${String(s)}`);
      continue;
    }
    try {
      for (const el of document.querySelectorAll(s)) {
        if (!seen.has(el)) {
          seen.add(el);
          result.push(el);
        }
      }
    } catch (error) {
      console.error(`insular: invalid target selector "${s}": ${String(error)}`);
    }
  }
  return result;
}
/** Resolve self, document, selector arrays, or scope targets. */
export function resolveTargets(target, event) {
  if (target === undefined || target === "self") {
    const el = event?.currentTarget;
    return el instanceof Element ? [el] : [];
  }
  if (target === "document") return [document.body];
  if (isScopeTarget(target)) return resolveScope(target, event);
  return queryTargets(target);
}
function resolveScope(target, event) {
  const registry = Object.getOwnPropertyDescriptor(globalThis, "__insularScopeRegistry")?.value;
  if (!isObject(registry) || !event) return [];
  const resolver = registry[target._salt_scope.kind];
  if (typeof resolver !== "function") return [];
  return resolver(target._salt_scope.selector, event);
}
