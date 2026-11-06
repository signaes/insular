/**
 * Salt action: set the `hidden` attribute on one or more targets.
 *
 * @module
 */

import { resolveTargets } from "../targets.ts";

/**
 * Set the `hidden` attribute on every matching target.
 *
 * Arguments: `[target]`.
 */
export function hide(event: Event, args: unknown[]): void {
  const [target] = args as [unknown];

  for (const el of resolveTargets(target, event)) {
    el.setAttribute("hidden", "");
  }
}
