/**
* Salt bridge action: submit to a backend endpoint that returns a component
* fragment with POST.
*
* @module
*/
import { bridgeRequest, formBody } from "../bridge.js";
/**
* Perform a POST request for a component fragment.
*
* Arguments: `[url, target?, swap?]`.
*
* When the event's current target is a `<form>`, its `FormData` is sent
* automatically.
*/
export function postComponent(event, args) {
  const [url, target, swap] = args;
  bridgeRequest({
    method: "POST",
    url,
    target,
    swap,
    body: formBody(event),
    event,
    headers: { "X-Insular-Component": "true" }
  });
}
