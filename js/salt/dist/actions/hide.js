/**
* Salt action: set the `hidden` attribute on one or more targets.
*
* @module
*/
import { queryTargets } from "../targets.js";
/**
* Set the `hidden` attribute on every element matching `selector`.
*
* Arguments: `[selector]`.
*/
export function hide(_event, args) {
  const [selector] = args;
  for (const el of queryTargets(selector)) {
    el.setAttribute("hidden", "");
  }
}
