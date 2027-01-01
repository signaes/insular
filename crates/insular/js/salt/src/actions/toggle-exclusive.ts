/**
 * Salt action: exclusive toggle for single-open groups.
 *
 * @module
 */

import {
  logActionError,
  readNonEmptyStringArg,
  readRequiredTargetArg,
} from "../core.ts";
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
  const errors: string[] = [];
  const group = readRequiredTargetArg(args, 0, "group", errors);
  const groupBad = errors.length > 0;
  const targetErrors = errors.length;
  const target = readRequiredTargetArg(args, 1, "target", errors);
  const targetBad = errors.length > targetErrors;
  const classErrors = errors.length;
  const className = readNonEmptyStringArg(args, 2, "className", errors);
  const classBad = errors.length > classErrors;

  if (errors.length > 0) logActionError("toggle-exclusive", errors);

  if (targetBad || classBad || className === undefined) return;

  const item = resolveTargets(target, event)[0];

  if (!item) return;

  if (item.classList.contains(className)) {
    item.classList.remove(className);
    return;
  }

  const groupTarget = groupBad ? [] : group;

  for (const member of resolveTargets(groupTarget, event)) {
    if (member !== item) member.classList.remove(className);
  }

  item.classList.add(className);
}
