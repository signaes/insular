/**
* Salt action: add a CSS class to one or more targets.
*
* @module
*/
import { resolveTargets } from "../targets.js";
/**
* Add `className` to every matching target.
*
* Arguments: `[target, className]`.
*/
export function addClass(event, args) {
  const [target, className] = args;
  for (const el of resolveTargets(target, event)) {
    el.classList.add(className);
  }
}
