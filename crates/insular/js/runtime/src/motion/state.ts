/**
 * Motion runtime state shared across the core and optional feature modules.
 *
 * @module
 */

import { parseMotionConfig, resolveTarget } from "./style.ts";

export type MotionConfig = Record<string, unknown>;

export type MotionState = {
  config: MotionConfig;
  base: Record<string, unknown>;
  current: Record<string, unknown>;
  gestures: Record<string, boolean>;
};

const motionStates = new WeakMap<Element, MotionState>();

const mountedMotion = new WeakSet<Element>();

export function hasMountedMotion(el: Element): boolean {
  return mountedMotion.has(el);
}

export function markMountedMotion(el: Element): void {
  mountedMotion.add(el);
}

export function getMotionState(el: Element): MotionState | null {
  return motionStates.get(el) ?? null;
}

export function setMotionState(el: Element, state: MotionState): void {
  motionStates.set(el, state);
}

export function createMotionState(config: MotionConfig): MotionState {
  const initial = resolveTarget(config, "initial") ?? {};
  const animate = resolveTarget(config, "animate");

  return {
    config,
    base: animate ?? initial,
    current: { ...initial },
    gestures: {},
  };
}

export function readConfig(el: Element, config: MotionConfig): MotionState {
  const existing = getMotionState(el);

  if (existing) {
    return existing;
  }

  const next = createMotionState(config);
  setMotionState(el, next);

  return next;
}

export function freshMotionState(el: Element): MotionState | null {
  const config = parseMotionConfig(el);

  if (!config) {
    return null;
  }

  return getMotionState(el) ?? createMotionState(config);
}
