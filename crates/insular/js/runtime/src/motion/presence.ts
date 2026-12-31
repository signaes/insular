/**
 * Exit animation bridge between the DOM patcher and the motion runtime.
 *
 * @module
 */

import { animateValues, transitionFor } from "./driver.ts";
import {
  parseMotionConfig,
  prefersReducedMotion,
  resolveTarget,
} from "./style.ts";
import { getMotionState } from "./state.ts";

type MotionExitHook = (el: Element) => boolean;

export function exitMotionElement(el: Element): boolean {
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

  const from = state
    ? { ...state.current }
    : (resolveTarget(config, "animate") ??
      resolveTarget(config, "initial") ??
      {});
  const remove = () => {
    el.parentNode?.removeChild(el);
  };

  animateValues(el, from, target, transitionFor(config), () => {}, remove);

  return true;
}

function exitHook(el: Element): boolean {
  if (!exitMotionElement(el)) {
    return false;
  }

  el.setAttribute("data-insular-motion-exiting", "");

  return true;
}

export function installMotionExitHook(): void {
  const host = globalThis as unknown as {
    __insularMotionExit?: MotionExitHook;
  };

  host.__insularMotionExit = exitHook;
}
