/**
 * Salt action: dispatch an `insular:message` custom event to one or more
 * targets.
 *
 * @module
 */

import { resolveTargets } from "../targets.ts";

/**
 * Dispatch `CustomEvent('insular:message', { detail: { kind, payload } })`
 * on every matching target.
 *
 * Arguments: `[target, kind, ...payload]`.
 */
export function send(event: Event, args: unknown[]): void {
  const [target, kind, ...payload] = args as [unknown, string, ...unknown[]];

  for (const el of resolveTargets(target, event)) {
    el.dispatchEvent(
      new CustomEvent("insular:message", {
        detail: { kind, payload },
        bubbles: true,
      }),
    );
  }
}
