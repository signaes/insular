/**
 * Salt action: set, remove, or toggle an HTML attribute on one or more targets.
 *
 * @module
 */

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
  const [target, name, value, off] = args as [
    unknown,
    unknown,
    unknown,
    unknown,
  ];

  if (typeof name !== "string" || name.length === 0) {
    console.error(
      `insular: set-attr requires a non-empty attribute name: ${String(name)}`,
    );
    return;
  }

  if (typeof value !== "string") {
    console.error(
      `insular: set-attr requires a string attribute value: ${String(value)}`,
    );
    return;
  }

  const toggling = off !== undefined;

  if (toggling && typeof off !== "string") {
    console.error(
      `insular: set-attr requires a string toggle value: ${String(off)}`,
    );
    return;
  }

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
