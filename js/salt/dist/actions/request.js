/**
* Salt bridge action: low-level HTTP request with full control.
*
* @module
*/
import { bridgeRequest } from "../bridge.js";
/**
* Perform an arbitrary HTTP request.
*
* Arguments: `[options]` where `options` is a JSON object string.
*/
export function request(event, args) {
  const [raw] = args;
  const opts = JSON.parse(raw);
  const { body, headers } = encodeBody(opts.body, opts.headers);
  bridgeRequest({
    method: opts.method,
    url: opts.url,
    target: opts.target,
    swap: opts.swap,
    body,
    headers,
    event
  });
}
function encodeBody(body, headers) {
  if (body === undefined || body === null) {
    return {
      body: undefined,
      headers
    };
  }
  if (typeof body === "string") {
    return {
      body,
      headers
    };
  }
  return {
    body: JSON.stringify(body),
    headers: {
      "Content-Type": "application/json",
      ...headers
    }
  };
}
