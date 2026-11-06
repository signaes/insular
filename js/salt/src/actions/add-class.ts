/**
 * Salt action: add a CSS class to one or more targets.
 *
 * @module
 */

import { resolveTargets } from "../targets.ts";

/**
 * Add `className` to every matching target.
 *
 * Arguments: `[target, className]`.
 */
export function addClass(event: Event, args: unknown[]): void {
  const [target, className] = args as [unknown, string];

  for (const el of resolveTargets(target, event)) {
    el.classList.add(className);
  }
}
