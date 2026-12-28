/**
 * Salt action: exclusive toggle for single-open groups.
 *
 * @module
 */

import { resolveTargets } from "../targets.ts";

/**
 * Toggle `className` on the trigger's item within an exclusive group.
 *
 * Opening a closed item closes every other member of the group; clicking the
 * open item closes it, so at most one member carries `className`.
 *
 * Arguments: `[group, target, className]`.
 */
export function toggleExclusive(event: Event, args: unknown[]): void {
  const [group, target, className] = args as [unknown, unknown, unknown];

  if (typeof className !== "string" || className.length === 0) {
    console.error(
      `insular: toggle-exclusive requires a non-empty class name: ${String(className)}`,
    );
    return;
  }

  const item = resolveTargets(target, event)[0];

  if (!item) return;

  if (item.classList.contains(className)) {
    item.classList.remove(className);
    return;
  }

  for (const member of resolveTargets(group, event)) {
    if (member !== item) member.classList.remove(className);
  }

  item.classList.add(className);
}
