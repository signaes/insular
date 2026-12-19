/** Salt target resolution. @module */

import { isObject } from "./core.ts";
import type { ScopeTarget } from "./scopes.ts";

function isScopeTarget(value: unknown): value is ScopeTarget {
  return (
    isObject(value) &&
    isObject(value._salt_scope) &&
    typeof value._salt_scope.kind === "string"
  );
}

/** Query deduplicated selector matches. */
export function queryTargets(selector: unknown): Element[] {
  const selectors: unknown[] = Array.isArray(selector) ? selector : [selector];
  const seen = new Set<Element>();
  const result: Element[] = [];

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
      console.error(
        `insular: invalid target selector "${s}": ${String(error)}`,
      );
    }
  }

  return result;
}

/** Resolve self, document, selector arrays, or scope targets. */
export function resolveTargets(target: unknown, event?: Event): Element[] {
  if (target === undefined || target === "self") {
    const el = event?.currentTarget;
    return el instanceof Element ? [el] : [];
  }

  if (target === "document") return [document.body];

  if (isScopeTarget(target)) return resolveScope(target, event);

  return queryTargets(target);
}

function resolveScope(target: ScopeTarget, event?: Event): Element[] {
  const registry: unknown = Object.getOwnPropertyDescriptor(
    globalThis,
    "__insularScopeRegistry",
  )?.value;

  if (!isObject(registry) || !event) return [];

  const resolver = registry[target._salt_scope.kind];

  if (typeof resolver !== "function") return [];

  return resolver(target._salt_scope.selector, event);
}
