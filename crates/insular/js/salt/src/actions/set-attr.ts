/**
 * Salt action: set, remove, or toggle an HTML attribute on one or more targets.
 *
 * @module
 */

import {
  logActionError,
  readNonEmptyStringArg,
  readOptionalStringArg,
  readRequiredTargetArg,
  readStringArg,
} from "../core.ts";
import { resolveTargets } from "../targets.ts";

/**
 * Set, remove, or toggle `name` on every matching target.
 *
 * Arguments: `[target, name, value, off?]`.
 *
 * With `off` omitted, sets `name` to `value`. With `off` given, toggles the
 * pair: when the attribute currently equals `value`, writes `off` (or removes
 * the attribute when `off` is the empty string); otherwise writes `value`.
 */
export function setAttr(event: Event, args: unknown[]): void {
  const errors: string[] = [];
  const target = readRequiredTargetArg(args, 0, "target", errors);
  const name = readNonEmptyStringArg(args, 1, "name", errors);
  const value = readStringArg(args, 2, "value", errors);
  const off = readOptionalStringArg(args, 3, "off", errors);

  if (errors.length > 0 || name === undefined || value === undefined) {
    logActionError("set-attr", errors);
    return;
  }

  const toggling = off !== undefined;

  for (const el of resolveTargets(target, event)) {
    if (!toggling) {
      el.setAttribute(name, value);
      continue;
    }

    if (el.getAttribute(name) !== value) {
      el.setAttribute(name, value);
      continue;
    }

    if (off === "") el.removeAttribute(name);
    else el.setAttribute(name, off);
  }
}
