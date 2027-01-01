/**
 * Salt bridge action: fetch a URL with GET and swap the response into a target.
 *
 * @module
 */

import { bridgeRequest, parseBridgeActionArgs } from "../bridge.ts";
import { logActionError } from "../core.ts";

/**
 * Perform a GET request.
 *
 * Arguments: `[url, target?, swap?]`.
 */
export function get(event: Event, args: unknown[]): void {
  const parsed = parseBridgeActionArgs(args);

  if (!parsed.ok) {
    logActionError("get", [parsed.error]);
    return;
  }

  const { url, target, swap } = parsed.value;

  bridgeRequest({
    method: "GET",
    url,
    target,
    swap,
    event,
  });
}
