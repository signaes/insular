/**
* Salt action: set the `hidden` attribute on one or more targets.
*
* @module
*/
import { resolveTargets } from "../targets.js";
/**
* Set the `hidden` attribute on every matching target.
*
* Arguments: `[target]`.
*/
export function hide(event, args) {
  const [target] = args;
  for (const el of resolveTargets(target, event)) {
    el.setAttribute("hidden", "");
  }
}
