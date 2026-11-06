/**
 * Resolve and deduplicate DOM targets from selectors, arrays, or scope targets.
 *
 * @module
 */

import type { ScopeTarget } from "./scopes.ts";

/**
 * Return `true` when `value` is a scope target object.
 */
function isScopeTarget(value: unknown): value is ScopeTarget {
  return (
    typeof value === "object" &&
    value !== null &&
    "_salt_scope" in value &&
    typeof (value as ScopeTarget)._salt_scope.kind === "string"
  );
}

/**
 * Query the document for every selector and return a deduplicated list of
 * matching elements in document order.
 */
export function queryTargets(selector: string | string[]): Element[] {
  const selectors = Array.isArray(selector) ? selector : [selector];
  const seen = new Set<Element>();
  const result: Element[] = [];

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
export function resolveTargets(target: unknown, event?: Event): Element[] {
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

  return queryTargets(target as string | string[]);
}

function resolveScope(target: ScopeTarget, event?: Event): Element[] {
  const registry = (
    globalThis as unknown as Record<string, unknown>
  ).__insularScopeRegistry as
    | Record<string, (selector: string | undefined, event: Event) => Element[]>
    | undefined;

  const resolver = registry?.[target._salt_scope.kind];

  if (!resolver || !event) {
    return [];
  }

  return resolver(target._salt_scope.selector, event);
}
