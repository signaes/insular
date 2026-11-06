/**
 * Salt action: toggle a CSS class on one or more targets.
 *
 * @module
 */

import { resolveTargets } from "../targets.ts";

/**
 * Toggle `className` on every matching target.
 *
 * Arguments: `[target, className]`.
 */
export function toggle(event: Event, args: unknown[]): void {
  const [target, className] = args as [unknown, string];

  for (const el of resolveTargets(target, event)) {
    el.classList.toggle(className);
  }
}
