/**
 * Salt action: remove a CSS class from one or more targets.
 *
 * @module
 */

import { resolveTargets } from "../targets.ts";

/**
 * Remove `className` from every matching target.
 *
 * Arguments: `[target, className]`.
 */
export function removeClass(event: Event, args: unknown[]): void {
  const [target, className] = args as [unknown, string];

  for (const el of resolveTargets(target, event)) {
    el.classList.remove(className);
  }
}
