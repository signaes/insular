/**
 * Spring physics driver for the motion runtime.
 *
 * @module
 */

import { registerMotionAnimation, type MotionTransition } from "./driver.ts";
import {
  applyMotionStyle,
  defaultMotionValue,
  motionNumber,
  scheduleMotionFrame,
} from "./style.ts";

export type SpringParams = {
  stiffness: number;
  damping: number;
  mass: number;
};

type SpringState = {
  value: number;
  velocity: number;
  target: number;
};

export function springStep(
  state: SpringState,
  params: SpringParams,
  dt: number,
): SpringState {
  const mass = Math.max(0.001, params.mass);
  const force =
    -params.stiffness * (state.value - state.target) -
    params.damping * state.velocity;
  const acceleration = force / mass;
  const velocity = state.velocity + acceleration * dt;
  const value = state.value + velocity * dt;

  return { value, velocity, target: state.target };
}

export function springSettled(state: SpringState): boolean {
  return (
    Math.abs(state.value - state.target) < 0.0005 &&
    Math.abs(state.velocity) < 0.0005
  );
}

export function springAnimate(
  el: Element,
  from: Record<string, unknown>,
  to: Record<string, unknown>,
  transition: MotionTransition,
  delayMs: number,
  onUpdate: (values: Record<string, unknown>) => void,
  done: () => void,
): void {
  const params: SpringParams = {
    stiffness: transition.stiffness,
    damping: transition.damping,
    mass: transition.mass,
  };
  const keys = [...new Set([...Object.keys(from), ...Object.keys(to)])].filter(
    (key) => motionNumber(from[key]) !== null || motionNumber(to[key]) !== null,
  );
  const states: Record<string, SpringState> = {};
  const targets: Record<string, number> = {};

  for (const key of keys) {
    const start = motionNumber(from[key]) ?? defaultMotionValue(key);
    const target = motionNumber(to[key]) ?? defaultMotionValue(key);

    states[key] = { value: start, velocity: 0, target };
    targets[key] = target;
  }

  let cancelled = false;
  let cancelTimer: (() => void) | null = null;
  let cancelFrame: (() => void) | null = null;

  const cancel = () => {
    cancelled = true;
    cancelTimer?.();
    cancelFrame?.();
  };

  registerMotionAnimation(el, cancel);

  const finish = () => {
    if (cancelled) {
      return;
    }

    cancelled = true;
    const finalValues: Record<string, unknown> = {};

    for (const key of keys) {
      finalValues[key] = targets[key];
    }

    applyMotionStyle(el, finalValues);
    onUpdate(finalValues);
    done();
  };

  const begin = () => {
    if (cancelled) {
      return;
    }

    if (keys.length === 0) {
      finish();
      return;
    }

    let frame = 0;
    const dt = 0.016;

    const step = () => {
      if (cancelled) {
        return;
      }

      const values: Record<string, unknown> = {};
      let allSettled = true;

      for (const key of keys) {
        states[key] = springStep(states[key], params, dt);
        values[key] = states[key].value;

        if (!springSettled(states[key])) {
          allSettled = false;
        }
      }

      if (allSettled || frame >= 600) {
        finish();
        return;
      }

      applyMotionStyle(el, values);
      onUpdate(values);
      frame += 1;
      cancelFrame = scheduleMotionFrame(step);
    };

    step();
  };

  if (delayMs > 0) {
    const timer = setTimeout(begin, delayMs);

    cancelTimer = () => clearTimeout(timer);
  } else {
    begin();
  }
}
