/**
* Salt action: remove the `hidden` attribute from one or more targets.
*
* @module
*/
import { queryTargets } from "../targets.js";
/**
* Remove the `hidden` attribute from every element matching `selector`.
*
* Arguments: `[selector]`.
*/
export function show(_event, args) {
  const [selector] = args;
  for (const el of queryTargets(selector)) {
    el.removeAttribute("hidden");
  }
}
