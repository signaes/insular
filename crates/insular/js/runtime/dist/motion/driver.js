/**
* Tween driver and transition parsing for the motion runtime.
*
* @module
*/
import { applyMotionStyle, defaultMotionValue, motionNumber, scheduleMotionFrame } from "./style.js";
import { springAnimate } from "./spring.js";
const activeAnimations = new WeakMap();
const EASINGS = {
  linear: (p) => p,
  ease: (p) => cubicBezier(p, .25, .1, .25, 1),
  "ease-in": (p) => p * p,
  "ease-out": (p) => 1 - (1 - p) * (1 - p),
  "ease-in-out": (p) => p < .5 ? 2 * p * p : 1 - Math.pow(-2 * p + 2, 2) / 2
};
export function stopMotionAnimation(el) {
  const active = activeAnimations.get(el);
  if (!active) {
    return;
  }
  activeAnimations.delete(el);
  active.cancel();
}
export function registerMotionAnimation(el, cancel) {
  stopMotionAnimation(el);
  activeAnimations.set(el, { cancel });
}
function cubicBezier(p, x1, y1, x2, y2) {
  const sample = (t, a, b) => 3 * a * t * (1 - t) * (1 - t) + 3 * b * t * t * (1 - t) + t * t * t;
  const slope = (t, a, b) => 3 * a * (1 - t) * (1 - t) + 6 * (b - a) * t * (1 - t) + 3 * (1 - b) * t * t;
  let t = p;
  for (let i = 0; i < 6; i += 1) {
    const error = sample(t, x1, x2) - p;
    const derivative = slope(t, x1, x2);
    if (Math.abs(error) < 1e-4 || Math.abs(derivative) < 1e-4) {
      break;
    }
    t -= error / derivative;
    t = Math.min(1, Math.max(0, t));
  }
  return sample(t, y1, y2);
}
export function easingFunction(easing) {
  if (Array.isArray(easing) && easing.length === 4) {
    const [x1, y1, x2, y2] = easing.map(Number);
    if ([
      x1,
      y1,
      x2,
      y2
    ].every(Number.isFinite)) {
      return (p) => cubicBezier(p, x1, y1, x2, y2);
    }
  }
  if (typeof easing === "string") {
    const named = EASINGS[easing];
    if (named) {
      return named;
    }
  }
  return EASINGS["ease-out"];
}
function easingText(easing) {
  if (Array.isArray(easing) && easing.length === 4) {
    const values = easing.map(Number);
    if (values.every(Number.isFinite)) {
      return `cubic-bezier(${values.join(",")})`;
    }
  }
  if (typeof easing === "string" && easing.length > 0) {
    return easing;
  }
  return "ease-out";
}
export function transitionFor(config) {
  const raw = config.transition;
  const transition = typeof raw === "object" && raw !== null && !Array.isArray(raw) ? raw : {};
  const hasSpring = transition.type === "spring" || "stiffness" in transition || "damping" in transition || "mass" in transition;
  const numberValue = (key, fallback) => {
    const value = motionNumber(transition[key]);
    return value === null ? fallback : value;
  };
  return {
    type: hasSpring ? "spring" : "tween",
    duration: numberValue("duration", .3),
    easing: transition.easing ?? "ease-out",
    delay: numberValue("delay", 0),
    stagger: numberValue("stagger", 0),
    stiffness: numberValue("stiffness", 100),
    damping: numberValue("damping", 10),
    mass: numberValue("mass", 1)
  };
}
export function transitionDelayMs(el, transition) {
  let staggerIndex = 0;
  if (transition.stagger > 0) {
    const parent = el.parentElement;
    if (parent && parent.children) {
      const siblings = Array.from(parent.children).filter((child) => child.hasAttribute("data-insular-motion"));
      staggerIndex = Math.max(0, siblings.indexOf(el));
    }
  }
  return Math.round(Math.max(0, transition.delay + staggerIndex * transition.stagger) * 1e3);
}
export function interpolateValues(from, to, progress) {
  const result = {};
  const keys = new Set([...Object.keys(from), ...Object.keys(to)]);
  for (const key of keys) {
    const start = motionNumber(from[key]) ?? defaultMotionValue(key);
    const end = motionNumber(to[key]) ?? defaultMotionValue(key);
    result[key] = start + (end - start) * progress;
  }
  return result;
}
function transformFrame(values) {
  const parts = [];
  const add = (key, format) => {
    const value = motionNumber(values[key]);
    if (value !== null) {
      parts.push(format(value));
    }
  };
  const formats = {
    x: (value) => `translateX(${String(value)}px)`,
    y: (value) => `translateY(${String(value)}px)`,
    scale: (value) => `scale(${String(value)})`,
    scaleX: (value) => `scaleX(${String(value)})`,
    scaleY: (value) => `scaleY(${String(value)})`,
    rotate: (value) => `rotate(${String(value)}deg)`
  };
  for (const key of [
    "x",
    "y",
    "scale",
    "scaleX",
    "scaleY",
    "rotate"
  ]) {
    add(key, formats[key]);
  }
  return parts.length > 0 ? parts.join(" ") : "none";
}
function cssFrame(values, hasOpacity, hasTransform) {
  const frame = {};
  if (hasOpacity) {
    frame.opacity = String(motionNumber(values.opacity) ?? 1);
  }
  if (hasTransform) {
    frame.transform = transformFrame(values);
  }
  return frame;
}
function animateWithWaapi(el, from, to, transition, delayMs, onUpdate, done) {
  const target = el;
  if (typeof target.animate !== "function") {
    return false;
  }
  const keys = [...new Set([...Object.keys(from), ...Object.keys(to)])];
  const hasOpacity = keys.includes("opacity");
  const hasTransform = keys.some((key) => key !== "opacity");
  const frames = [cssFrame(from, hasOpacity, hasTransform), cssFrame(to, hasOpacity, hasTransform)];
  const durationMs = Math.max(0, transition.duration) * 1e3;
  let animation;
  try {
    animation = target.animate(frames, {
      duration: durationMs,
      delay: delayMs,
      easing: easingText(transition.easing),
      fill: "forwards"
    });
  } catch {
    return false;
  }
  let finished = false;
  let timer = null;
  const finish = () => {
    if (finished) {
      return;
    }
    finished = true;
    activeAnimations.delete(el);
    applyMotionStyle(el, to);
    onUpdate(to);
    try {
      animation.cancel?.();
    } catch {}
    done();
  };
  const cancel = () => {
    finished = true;
    if (timer !== null) {
      clearTimeout(timer);
    }
    try {
      animation.cancel?.();
    } catch {}
  };
  registerMotionAnimation(el, cancel);
  if (animation.finished && typeof animation.finished.then === "function") {
    animation.finished.then(finish, () => {
      // Cancellation rejects the finished promise; nothing to finish.
    });
  } else if (typeof animation.addEventListener === "function") {
    animation.addEventListener("finish", finish);
  } else {
    timer = setTimeout(finish, delayMs + durationMs);
  }
  return true;
}
function animateWithFrames(el, from, to, transition, delayMs, onUpdate, done) {
  const durationMs = Math.max(0, transition.duration) * 1e3;
  const ease = easingFunction(transition.easing);
  let cancelled = false;
  let cancelTimer = null;
  let cancelFrame = null;
  const finish = () => {
    if (cancelled) {
      return;
    }
    cancelled = true;
    activeAnimations.delete(el);
    applyMotionStyle(el, to);
    onUpdate(to);
    done();
  };
  const cancel = () => {
    cancelled = true;
    cancelTimer?.();
    cancelFrame?.();
  };
  registerMotionAnimation(el, cancel);
  const begin = () => {
    if (cancelled) {
      return;
    }
    if (durationMs <= 0) {
      finish();
      return;
    }
    const start = Date.now();
    const step = () => {
      if (cancelled) {
        return;
      }
      const progress = Math.min(1, (Date.now() - start) / durationMs);
      const values = interpolateValues(from, to, ease(progress));
      applyMotionStyle(el, values);
      onUpdate(values);
      if (progress >= 1) {
        finish();
        return;
      }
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
export function animateValues(el, from, to, transition, onUpdate, done) {
  stopMotionAnimation(el);
  const delayMs = transitionDelayMs(el, transition);
  if (transition.type === "spring" && typeof springAnimate === "function") {
    springAnimate(el, from, to, transition, delayMs, onUpdate, done);
    return;
  }
  if (animateWithWaapi(el, from, to, transition, delayMs, onUpdate, done)) {
    return;
  }
  animateWithFrames(el, from, to, transition, delayMs, onUpdate, done);
}
