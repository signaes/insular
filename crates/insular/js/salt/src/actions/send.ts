/**
 * Salt action: dispatch an `insular:message` custom event to one or more
 * targets.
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
 * Dispatch `CustomEvent('insular:message', { detail: { kind, payload } })`
 * on every matching target.
 *
 * Arguments: `[target, kind, ...payload]`.
 */
export function send(event: Event, args: unknown[]): void {
  const errors: string[] = [];
  const target = readRequiredTargetArg(args, 0, "target", errors);
  const kind = readNonEmptyStringArg(args, 1, "kind", errors);

  if (errors.length > 0 || kind === undefined) {
    logActionError("send", errors);
    return;
  }

  const payload = args.slice(2);

  for (const el of resolveTargets(target, event)) {
    el.dispatchEvent(
      new CustomEvent("insular:message", {
        detail: { kind, payload },
        bubbles: true,
      }),
    );
  }
}
