/**
* Salt action: add a CSS class to one or more targets.
*
* @module
*/
import { queryTargets } from "../targets.js";
/**
* Add `className` to every element matching `selector`.
*
* Arguments: `[selector, className]`.
*/
export function addClass(_event, args) {
  const [selector, className] = args;
  for (const el of queryTargets(selector)) {
    el.classList.add(className);
  }
}
