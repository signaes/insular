/**
 * Salt bridge action: fetch a URL with GET and swap the response into a target.
 *
 * @module
 */

import { bridgeRequest } from "../bridge.ts";

/**
 * Perform a GET request.
 *
 * Arguments: `[url, target?, swap?]`.
 */
export function get(event: Event, args: unknown[]): void {
  const [url, target, swap] = args as [string, unknown?, string?];

  bridgeRequest({
    method: "GET",
    url,
    target,
    swap,
    event,
  });
}
