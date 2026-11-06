/**
* Salt action: toggle a CSS class on one or more targets.
*
* @module
*/
import { queryTargets } from "../targets.js";
/**
* Toggle `className` on every element matching `selector`.
*
* Arguments: `[selector, className]`.
*/
export function toggle(_event, args) {
  const [selector, className] = args;
  for (const el of queryTargets(selector)) {
    el.classList.toggle(className);
  }
}
