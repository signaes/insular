/**
 * Salt action: set the `hidden` attribute on one or more targets.
 *
 * @module
 */

import { queryTargets } from "../targets.ts";

/**
 * Set the `hidden` attribute on every element matching `selector`.
 *
 * Arguments: `[selector]`.
 */
export function hide(_event: Event, args: unknown[]): void {
  const [selector] = args as [string | string[]];

  for (const el of queryTargets(selector)) {
    el.setAttribute("hidden", "");
  }
}
