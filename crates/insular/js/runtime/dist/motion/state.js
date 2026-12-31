/**
* Motion runtime state shared across the core and optional feature modules.
*
* @module
*/
import { parseMotionConfig, resolveTarget } from "./style.js";
const motionStates = new WeakMap();
const mountedMotion = new WeakSet();
export function hasMountedMotion(el) {
  return mountedMotion.has(el);
}
export function markMountedMotion(el) {
  mountedMotion.add(el);
}
export function getMotionState(el) {
  return motionStates.get(el) ?? null;
}
export function setMotionState(el, state) {
  motionStates.set(el, state);
}
export function createMotionState(config) {
  const initial = resolveTarget(config, "initial") ?? {};
  const animate = resolveTarget(config, "animate");
  return {
    config,
    base: animate ?? initial,
    current: { ...initial },
    gestures: {}
  };
}
export function readConfig(el, config) {
  const existing = getMotionState(el);
  if (existing) {
    return existing;
  }
  const next = createMotionState(config);
  setMotionState(el, next);
  return next;
}
export function freshMotionState(el) {
  const config = parseMotionConfig(el);
  if (!config) {
    return null;
  }
  return getMotionState(el) ?? createMotionState(config);
}
