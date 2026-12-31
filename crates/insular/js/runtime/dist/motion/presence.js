/**
* Exit animation bridge between the DOM patcher and the motion runtime.
*
* @module
*/
import { animateValues, transitionFor } from "./driver.js";
import { parseMotionConfig, prefersReducedMotion, resolveTarget } from "./style.js";
import { getMotionState } from "./state.js";
export function exitMotionElement(el) {
  const state = getMotionState(el);
  const config = state ? state.config : parseMotionConfig(el);
  if (!config || config.exit === undefined) {
    return false;
  }
  const target = resolveTarget(config, "exit");
  if (!target) {
    return false;
  }
  const doc = el.ownerDocument ?? document;
  if (prefersReducedMotion(doc)) {
    return false;
  }
  const from = state ? { ...state.current } : resolveTarget(config, "animate") ?? resolveTarget(config, "initial") ?? {};
  const remove = () => {
    el.parentNode?.removeChild(el);
  };
  animateValues(el, from, target, transitionFor(config), () => {}, remove);
  return true;
}
export function installMotionExitHook() {
  const host = globalThis;
  host.__insularMotionExit = exitMotionElement;
}
