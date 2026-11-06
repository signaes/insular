/**
* Salt action: dispatch an `insular:message` custom event to one or more
* targets.
*
* @module
*/
import { resolveTargets } from "../targets.js";
/**
* Dispatch `CustomEvent('insular:message', { detail: { kind, payload } })`
* on every matching target.
*
* Arguments: `[target, kind, ...payload]`.
*/
export function send(event, args) {
  const [target, kind, ...payload] = args;
  for (const el of resolveTargets(target, event)) {
    el.dispatchEvent(new CustomEvent("insular:message", {
      detail: {
        kind,
        payload
      },
      bubbles: true
    }));
  }
}
