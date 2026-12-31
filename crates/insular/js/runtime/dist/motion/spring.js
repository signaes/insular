/**
* Spring physics driver for the motion runtime.
*
* @module
*/
import { registerMotionAnimation } from "./driver.js";
import { applyMotionStyle, defaultMotionValue, motionNumber, scheduleMotionFrame } from "./style.js";
export function springStep(state, params, dt) {
  const mass = Math.max(.001, params.mass);
  const force = -params.stiffness * (state.value - state.target) - params.damping * state.velocity;
  const acceleration = force / mass;
  const velocity = state.velocity + acceleration * dt;
  const value = state.value + velocity * dt;
  return {
    value,
    velocity,
    target: state.target
  };
}
export function springSettled(state) {
  return Math.abs(state.value - state.target) < 5e-4 && Math.abs(state.velocity) < 5e-4;
}
export function springAnimate(el, from, to, transition, delayMs, onUpdate, done) {
  const params = {
    stiffness: transition.stiffness,
    damping: transition.damping,
    mass: transition.mass
  };
  const keys = [...new Set([...Object.keys(from), ...Object.keys(to)])].filter((key) => motionNumber(from[key]) !== null || motionNumber(to[key]) !== null);
  const states = {};
  const targets = {};
  for (const key of keys) {
    const start = motionNumber(from[key]) ?? defaultMotionValue(key);
    const target = motionNumber(to[key]) ?? defaultMotionValue(key);
    states[key] = {
      value: start,
      velocity: 0,
      target
    };
    targets[key] = target;
  }
  let cancelled = false;
  let cancelTimer = null;
  let cancelFrame = null;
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
    const finalValues = {};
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
    const dt = .016;
    const step = () => {
      if (cancelled) {
        return;
      }
      const values = {};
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
