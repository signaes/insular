/**
 * Salt bridge action: submit to a backend endpoint that returns a component
 * fragment with POST.
 *
 * @module
 */

import { bridgeRequest } from "../bridge.ts";

/**
 * Perform a POST request for a component fragment.
 *
 * Arguments: `[url, target?, swap?]`.
 *
 * When the event's current target is a `<form>`, its `FormData` is sent
 * automatically.
 */
export function postComponent(event: Event, args: unknown[]): void {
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
    headers: { "X-Insular-Component": "true" },
  });
}
