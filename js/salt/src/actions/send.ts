/**
 * Salt action: dispatch an `insular:message` custom event to one or more
 * targets.
 *
 * @module
 */

import { queryTargets } from "../targets.ts";

/**
 * Dispatch `CustomEvent('insular:message', { detail: { kind, payload } })`
 * on every element matching `selector`.
 *
 * Arguments: `[selector, kind, ...payload]`.
 */
export function send(_event: Event, args: unknown[]): void {
  const [selector, kind, ...payload] = args as [
    string | string[],
    string,
    ...unknown[],
  ];

  for (const el of queryTargets(selector)) {
    el.dispatchEvent(
      new CustomEvent("insular:message", {
        detail: { kind, payload },
        bubbles: true,
      }),
    );
  }
}
