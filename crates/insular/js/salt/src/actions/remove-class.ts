/**
 * Salt action: remove a CSS class from one or more targets.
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
 * Remove `className` from every matching target.
 *
 * Arguments: `[target, className]`.
 */
export function removeClass(event: Event, args: unknown[]): void {
  const errors: string[] = [];
  const target = readRequiredTargetArg(args, 0, "target", errors);
  const className = readNonEmptyStringArg(args, 1, "className", errors);

  if (errors.length > 0 || className === undefined) {
    logActionError("remove-class", errors);
    return;
  }

  for (const el of resolveTargets(target, event))
    el.classList.remove(className);
}
