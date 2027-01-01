/**
 * Salt bridge action: fetch a URL with POST and swap the response into a target.
 *
 * @module
 */

import { bridgeRequest, formBody, parseBridgeActionArgs } from "../bridge.ts";
import { logActionError } from "../core.ts";

/**
 * Perform a POST request.
 *
 * Arguments: `[url, target?, swap?]`.
 *
 * When the event's current target is a `<form>`, its `FormData` is sent
 * automatically.
 */
export function post(event: Event, args: unknown[]): void {
  const parsed = parseBridgeActionArgs(args);

  if (!parsed.ok) {
    logActionError("post", [parsed.error]);
    return;
  }

  const { url, target, swap } = parsed.value;

  bridgeRequest({
    method: "POST",
    url,
    target,
    swap,
    body: formBody(event),
    event,
  });
}
