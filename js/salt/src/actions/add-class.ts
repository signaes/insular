/**
 * Salt action: add a CSS class to one or more targets.
 *
 * @module
 */

import { queryTargets } from "../targets.ts";

/**
 * Add `className` to every element matching `selector`.
 *
 * Arguments: `[selector, className]`.
 */
export function addClass(_event: Event, args: unknown[]): void {
  const [selector, className] = args as [string | string[], string];

  for (const el of queryTargets(selector)) {
    el.classList.add(className);
  }
}
