/**
 * Salt bridge action: fetch a component fragment with GET and swap it into a
 * target.
 *
 * @module
 */

import { bridgeRequest } from "../bridge.ts";

/**
 * Perform a GET request for a component fragment.
 *
 * Arguments: `[url, target?, swap?]`.
 */
export function getComponent(event: Event, args: unknown[]): void {
  const [url, target, swap] = args as [string, unknown?, string?];

  bridgeRequest({
    method: "GET",
    url,
    target,
    swap,
    event,
    headers: { "X-Insular-Component": "true" },
  });
}
