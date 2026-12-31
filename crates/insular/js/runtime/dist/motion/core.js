/**
* Core motion runtime: mount declarative motion elements, drive enter and
* gesture animations, and keep the serialized config on the element.
*
* @module
*/
import { animateValues, transitionFor, stopMotionAnimation } from "./driver.js";
import { bindMotionGestures } from "./gesture.js";
import { applyMotionStyle, mergeValues, parseMotionConfig, prefersReducedMotion, resolveTarget } from "./style.js";
import { createMotionState, hasMountedMotion, markMountedMotion, setMotionState } from "./state.js";
const GESTURE_KEYS = {
  hover: "whileHover",
  focus: "whileFocus",
  tap: "whileTap"
};
const GESTURE_ORDER = [
  "hover",
  "focus",
  "tap"
];
function markReady(el) {
  el.setAttribute("data-insular-motion-ready", "");
}
function gestureTarget(state) {
  let target = { ...state.base };
  for (const gesture of GESTURE_ORDER) {
    if (!state.gestures[gesture]) {
      continue;
    }
    const key = GESTURE_KEYS[gesture];
    const extra = resolveTarget(state.config, key);
    if (extra) {
      target = mergeValues(target, extra);
    }
  }
  return target;
}
function animateToTarget(el, state, target, transition) {
  animateValues(el, { ...state.current }, target, transition, (values) => {
    state.current = { ...values };
  }, () => {
    state.current = { ...target };
    markReady(el);
  });
}
function onGesture(el, state, transition, name, active) {
  state.gestures[name] = active;
  animateToTarget(el, state, gestureTarget(state), transition);
}
function mountElement(el, doc) {
  if (hasMountedMotion(el)) {
    return;
  }
  const config = parseMotionConfig(el);
  if (!config) {
    console.error("insular: invalid motion config");
    return;
  }
  markMountedMotion(el);
  const state = createMotionState(config);
  setMotionState(el, state);
  const transition = transitionFor(config);
  const reduced = prefersReducedMotion(doc);
  const initial = resolveTarget(config, "initial");
  const animate = resolveTarget(config, "animate");
  if (reduced) {
    state.current = { ...state.base };
    applyMotionStyle(el, state.current);
    markReady(el);
    return;
  }
  if (initial) {
    state.current = { ...initial };
    applyMotionStyle(el, state.current);
    if (animate) {
      animateToTarget(el, state, animate, transition);
    } else {
      markReady(el);
    }
  } else {
    state.current = { ...state.base };
    applyMotionStyle(el, state.current);
    markReady(el);
  }
  if (typeof bindMotionGestures === "function") {
    bindMotionGestures(el, config, (name, active) => {
      onGesture(el, state, transition, name, active);
    });
  }
}
export function mountMotion(scope = document) {
  const elements = [];
  const maybeElement = scope;
  const matches = typeof maybeElement.matches === "function" ? maybeElement.matches.bind(maybeElement) : null;
  if (matches && matches("[data-insular-motion]")) {
    elements.push(maybeElement);
  }
  if (typeof scope.querySelectorAll !== "function") {
    return;
  }
  for (const node of Array.from(scope.querySelectorAll("[data-insular-motion]"))) {
    elements.push(node);
  }
  for (const el of elements) {
    const doc = el.ownerDocument ?? document;
    mountElement(el, doc);
  }
}
export function unmountMotion(el) {
  stopMotionAnimation(el);
}
