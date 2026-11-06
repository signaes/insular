/**
* Salt action: remove a CSS class from one or more targets.
*
* @module
*/
import { resolveTargets } from "../targets.js";
/**
* Remove `className` from every matching target.
*
* Arguments: `[target, className]`.
*/
export function removeClass(event, args) {
  const [target, className] = args;
  for (const el of resolveTargets(target, event)) {
    el.classList.remove(className);
  }
}
