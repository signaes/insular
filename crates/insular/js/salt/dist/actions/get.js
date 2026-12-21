/**
* Salt bridge action: fetch a URL with GET and swap the response into a target.
*
* @module
*/
import { bridgeRequest } from "../bridge.js";
/**
* Perform a GET request.
*
* Arguments: `[url, target?, swap?]`.
*/
export function get(event, args) {
  const [url, target, swap] = args;
  bridgeRequest({
    method: "GET",
    url,
    target,
    swap,
    event
  });
}
