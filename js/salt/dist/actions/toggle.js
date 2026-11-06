/**
* Salt action: toggle a CSS class on one or more targets.
*
* @module
*/
import { resolveTargets } from "../targets.js";
/**
* Toggle `className` on every matching target.
*
* Arguments: `[target, className]`.
*/
export function toggle(event, args) {
  const [target, className] = args;
  for (const el of resolveTargets(target, event)) {
    el.classList.toggle(className);
  }
}
