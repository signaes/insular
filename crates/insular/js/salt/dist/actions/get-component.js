/**
* Salt bridge action: fetch a component fragment with GET and swap it into a
* target.
*
* @module
*/
import { bridgeRequest } from "../bridge.js";
/**
* Perform a GET request for a component fragment.
*
* Arguments: `[url, target?, swap?]`.
*/
export function getComponent(event, args) {
  const [url, target, swap] = args;
  bridgeRequest({
    method: "GET",
    url,
    target,
    swap,
    event,
    headers: { "X-Insular-Component": "true" }
  });
}
