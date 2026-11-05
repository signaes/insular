/**
 * Salt action: remove the `hidden` attribute from one or more targets.
 *
 * @module
 */

import { queryTargets } from "../targets.ts";

/**
 * Remove the `hidden` attribute from every element matching `selector`.
 *
 * Arguments: `[selector]`.
 */
export function show(_event: Event, args: unknown[]): void {
  const [selector] = args as [string | string[]];

  for (const el of queryTargets(selector)) {
    el.removeAttribute("hidden");
  }
}
