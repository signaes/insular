/**
* Salt action: remove a CSS class from one or more targets.
*
* @module
*/
import { queryTargets } from "../targets.js";
/**
* Remove `className` from every element matching `selector`.
*
* Arguments: `[selector, className]`.
*/
export function removeClass(_event, args) {
  const [selector, className] = args;
  for (const el of queryTargets(selector)) {
    el.classList.remove(className);
  }
}
