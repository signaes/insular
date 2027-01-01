/**
 * Salt action: remove the `hidden` attribute from one or more targets.
 *
 * @module
 */

import { logActionError, readOptionalTargetArg } from "../core.ts";
import { resolveTargets } from "../targets.ts";

/**
 * Remove the `hidden` attribute from every matching target.
 *
 * Arguments: `[target]`.
 */
export function show(event: Event, args: unknown[]): void {
  const errors: string[] = [];
  const target = readOptionalTargetArg(args, 0, "target", errors);

  if (errors.length > 0) {
    logActionError("show", errors);
    return;
  }

  for (const el of resolveTargets(target, event)) el.removeAttribute("hidden");
}
