/**
 * Salt bridge action: fetch a component fragment with GET and swap it into a
 * target.
 *
 * @module
 */

import { bridgeRequest, parseBridgeActionArgs } from "../bridge.ts";
import { logActionError } from "../core.ts";

/**
 * Perform a GET request for a component fragment.
 *
 * Arguments: `[url, target?, swap?]`.
 */
export function getComponent(event: Event, args: unknown[]): void {
  const parsed = parseBridgeActionArgs(args);

  if (!parsed.ok) {
    logActionError("get-component", [parsed.error]);
    return;
  }

  const { url, target, swap } = parsed.value;

  bridgeRequest({
    method: "GET",
    url,
    target,
    swap,
    event,
    headers: { "X-Insular-Component": "true" },
  });
}
