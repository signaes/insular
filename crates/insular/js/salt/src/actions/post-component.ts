/**
 * Salt bridge action: submit to a backend endpoint that returns a component
 * fragment with POST.
 *
 * @module
 */

import { bridgeRequest, formBody, parseBridgeActionArgs } from "../bridge.ts";
import { logActionError } from "../core.ts";

/**
 * Perform a POST request for a component fragment.
 *
 * Arguments: `[url, target?, swap?]`.
 *
 * When the event's current target is a `<form>`, its `FormData` is sent
 * automatically.
 */
export function postComponent(event: Event, args: unknown[]): void {
  const parsed = parseBridgeActionArgs(args);

  if (!parsed.ok) {
    logActionError("post-component", [parsed.error]);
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
    headers: { "X-Insular-Component": "true" },
  });
}
