/**
 * Salt action: remove the `hidden` attribute from one or more targets.
 *
 * @module
 */

import { resolveTargets } from "../targets.ts";

/**
 * Remove the `hidden` attribute from every matching target.
 *
 * Arguments: `[target]`.
 */
export function show(event: Event, args: unknown[]): void {
  const [target] = args as [unknown];

  for (const el of resolveTargets(target, event)) {
    el.removeAttribute("hidden");
  }
}
