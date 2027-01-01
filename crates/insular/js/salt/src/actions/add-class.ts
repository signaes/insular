/**
 * Salt action: add a CSS class to one or more targets.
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
 * Add `className` to every matching target.
 *
 * Arguments: `[target, className]`.
 */
export function addClass(event: Event, args: unknown[]): void {
  const errors: string[] = [];
  const target = readRequiredTargetArg(args, 0, "target", errors);
  const className = readNonEmptyStringArg(args, 1, "className", errors);

  if (errors.length > 0 || className === undefined) {
    logActionError("add-class", errors);
    return;
  }

  for (const el of resolveTargets(target, event)) el.classList.add(className);
}
