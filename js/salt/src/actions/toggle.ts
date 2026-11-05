/**
 * Salt action: toggle a CSS class on one or more targets.
 *
 * @module
 */

import { queryTargets } from "../targets.ts";

/**
 * Toggle `className` on every element matching `selector`.
 *
 * Arguments: `[selector, className]`.
 */
export function toggle(_event: Event, args: unknown[]): void {
  const [selector, className] = args as [string | string[], string];

  for (const el of queryTargets(selector)) {
    el.classList.toggle(className);
  }
}
