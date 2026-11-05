/**
 * Salt action: remove a CSS class from one or more targets.
 *
 * @module
 */

import { queryTargets } from "../targets.ts";

/**
 * Remove `className` from every element matching `selector`.
 *
 * Arguments: `[selector, className]`.
 */
export function removeClass(_event: Event, args: unknown[]): void {
  const [selector, className] = args as [string | string[], string];

  for (const el of queryTargets(selector)) {
    el.classList.remove(className);
  }
}
