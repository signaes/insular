/**
* Salt bridge action: fetch a URL with POST and swap the response into a target.
*
* @module
*/
import { bridgeRequest, formBody } from "../bridge.js";
/**
* Perform a POST request.
*
* Arguments: `[url, target?, swap?]`.
*
* When the event's current target is a `<form>`, its `FormData` is sent
* automatically.
*/
export function post(event, args) {
  const [url, target, swap] = args;
  bridgeRequest({
    method: "POST",
    url,
    target,
    swap,
    body: formBody(event),
    event
  });
}
