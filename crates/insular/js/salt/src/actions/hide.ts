/**
 * Salt action: set the `hidden` attribute on one or more targets.
 *
 * @module
 */

import { logActionError, readOptionalTargetArg } from "../core.ts";
import { resolveTargets } from "../targets.ts";

/**
 * Set the `hidden` attribute on every matching target.
 *
 * Arguments: `[target]`.
 */
export function hide(event: Event, args: unknown[]): void {
  const errors: string[] = [];
  const target = readOptionalTargetArg(args, 0, "target", errors);

  if (errors.length > 0) {
    logActionError("hide", errors);
    return;
  }

  for (const el of resolveTargets(target, event)) el.setAttribute("hidden", "");
}
