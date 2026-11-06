/**
* Salt action: remove the `hidden` attribute from one or more targets.
*
* @module
*/
import { resolveTargets } from "../targets.js";
/**
* Remove the `hidden` attribute from every matching target.
*
* Arguments: `[target]`.
*/
export function show(event, args) {
  const [target] = args;
  for (const el of resolveTargets(target, event)) {
    el.removeAttribute("hidden");
  }
}
