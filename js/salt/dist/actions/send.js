/**
* Salt action: dispatch an `insular:message` custom event to one or more
* targets.
*
* @module
*/
import { queryTargets } from "../targets.js";
/**
* Dispatch `CustomEvent('insular:message', { detail: { kind, payload } })`
* on every element matching `selector`.
*
* Arguments: `[selector, kind, ...payload]`.
*/
export function send(_event, args) {
  const [selector, kind, ...payload] = args;
  for (const el of queryTargets(selector)) {
    el.dispatchEvent(new CustomEvent("insular:message", {
      detail: {
        kind,
        payload
      },
      bubbles: true
    }));
  }
}
