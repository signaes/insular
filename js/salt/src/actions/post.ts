/**
 * Salt bridge action: fetch a URL with POST and swap the response into a target.
 *
 * @module
 */

import { bridgeRequest } from "../bridge.ts";

/**
 * Perform a POST request.
 *
 * Arguments: `[url, target?, swap?]`.
 *
 * When the event's current target is a `<form>`, its `FormData` is sent
 * automatically.
 */
export function post(event: Event, args: unknown[]): void {
  const [url, target, swap] = args as [string, unknown?, string?];
  const trigger = event.currentTarget;
  const body = trigger instanceof HTMLFormElement ? new FormData(trigger) : undefined;

  bridgeRequest({
    method: "POST",
    url,
    target,
    swap,
    body,
    event,
  });
}
