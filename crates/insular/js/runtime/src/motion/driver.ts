/**
 * Tween driver and transition parsing for the motion runtime.
 *
 * @module
 */

import {
  applyMotionStyle,
  defaultMotionValue,
  motionNumber,
  scheduleMotionFrame,
} from "./style.ts";
import { springAnimate } from "./spring.ts";

export type MotionTransition = {
  type: "tween" | "spring";
  duration: number;
  easing: unknown;
  delay: number;
  stagger: number;
  stiffness: number;
  damping: number;
  mass: number;
};

type EasingFunction = (progress: number) => number;

type AnimationHandle = {
  cancel: () => void;
};

type WaapiAnimation = {
  finished?: Promise<unknown>;
  cancel?: () => void;
  addEventListener?: (type: string, listener: () => void) => void;
};

const activeAnimations = new WeakMap<Element, AnimationHandle>();

const EASINGS: Record<string, EasingFunction> = {
  linear: (p) => p,
  ease: (p) => cubicBezier(p, 0.25, 0.1, 0.25, 1),
  "ease-in": (p) => p * p,
  "ease-out": (p) => 1 - (1 - p) * (1 - p),
  "ease-in-out": (p) => (p < 0.5 ? 2 * p * p : 1 - Math.pow(-2 * p + 2, 2) / 2),
};

export function stopMotionAnimation(el: Element): void {
  const active = activeAnimations.get(el);

  if (!active) {
    return;
  }

  activeAnimations.delete(el);
  active.cancel();
}

export function registerMotionAnimation(el: Element, cancel: () => void): void {
  stopMotionAnimation(el);
  activeAnimations.set(el, { cancel });
}

function cubicBezier(
  p: number,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
): number {
  const sample = (t: number, a: number, b: number) =>
    3 * a * t * (1 - t) * (1 - t) + 3 * b * t * t * (1 - t) + t * t * t;
  const slope = (t: number, a: number, b: number) =>
    3 * a * (1 - t) * (1 - t) + 6 * (b - a) * t * (1 - t) + 3 * (1 - b) * t * t;
  let t = p;

  for (let i = 0; i < 6; i += 1) {
    const error = sample(t, x1, x2) - p;
    const derivative = slope(t, x1, x2);

    if (Math.abs(error) < 0.0001 || Math.abs(derivative) < 0.0001) {
      break;
    }

    t -= error / derivative;
    t = Math.min(1, Math.max(0, t));
  }

  return sample(t, y1, y2);
}

export function easingFunction(easing: unknown): EasingFunction {
  if (Array.isArray(easing) && easing.length === 4) {
    const [x1, y1, x2, y2] = easing.map(Number);

    if ([x1, y1, x2, y2].every(Number.isFinite)) {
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

function easingText(easing: unknown): string {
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

export function transitionFor(
  config: Record<string, unknown>,
): MotionTransition {
  const raw = config.transition;
  const transition: Record<string, unknown> =
    typeof raw === "object" && raw !== null && !Array.isArray(raw)
      ? (raw as Record<string, unknown>)
      : {};
  const hasSpring =
    transition.type === "spring" ||
    "stiffness" in transition ||
    "damping" in transition ||
    "mass" in transition;
  const numberValue = (key: string, fallback: number) => {
    const value = motionNumber(transition[key]);

    return value === null ? fallback : value;
  };

  return {
    type: hasSpring ? "spring" : "tween",
    duration: numberValue("duration", 0.3),
    easing: transition.easing ?? "ease-out",
    delay: numberValue("delay", 0),
    stagger: numberValue("stagger", 0),
    stiffness: numberValue("stiffness", 100),
    damping: numberValue("damping", 10),
    mass: numberValue("mass", 1),
  };
}

export function transitionDelayMs(
  el: Element,
  transition: MotionTransition,
): number {
  let staggerIndex = 0;

  if (transition.stagger > 0) {
    const parent = el.parentElement;

    if (parent && parent.children) {
      const siblings = Array.from(parent.children).filter((child) =>
        child.hasAttribute("data-insular-motion"),
      );

      staggerIndex = Math.max(0, siblings.indexOf(el));
    }
  }

  return Math.round(
    Math.max(0, transition.delay + staggerIndex * transition.stagger) * 1000,
  );
}

export function interpolateValues(
  from: Record<string, unknown>,
  to: Record<string, unknown>,
  progress: number,
): Record<string, unknown> {
  const result: Record<string, unknown> = {};
  const keys = new Set([...Object.keys(from), ...Object.keys(to)]);

  for (const key of keys) {
    const start = motionNumber(from[key]) ?? defaultMotionValue(key);
    const end = motionNumber(to[key]) ?? defaultMotionValue(key);

    result[key] = start + (end - start) * progress;
  }

  return result;
}

function transformFrame(values: Record<string, unknown>): string {
  const parts: string[] = [];
  const add = (key: string, format: (value: number) => string) => {
    const value = motionNumber(values[key]);

    if (value !== null) {
      parts.push(format(value));
    }
  };

  const formats: Record<string, (value: number) => string> = {
    x: (value) => `translateX(${String(value)}px)`,
    y: (value) => `translateY(${String(value)}px)`,
    scale: (value) => `scale(${String(value)})`,
    scaleX: (value) => `scaleX(${String(value)})`,
    scaleY: (value) => `scaleY(${String(value)})`,
    rotate: (value) => `rotate(${String(value)}deg)`,
  };

  for (const key of ["x", "y", "scale", "scaleX", "scaleY", "rotate"]) {
    add(key, formats[key]);
  }

  return parts.length > 0 ? parts.join(" ") : "none";
}

function cssFrame(
  values: Record<string, unknown>,
  hasOpacity: boolean,
  hasTransform: boolean,
): Record<string, string> {
  const frame: Record<string, string> = {};

  if (hasOpacity) {
    frame.opacity = String(motionNumber(values.opacity) ?? 1);
  }

  if (hasTransform) {
    frame.transform = transformFrame(values);
  }

  return frame;
}

type AnimateElement = Element & {
  animate?: (
    keyframes: Record<string, string>[],
    options: Record<string, unknown>,
  ) => WaapiAnimation;
};

function animateWithWaapi(
  el: Element,
  from: Record<string, unknown>,
  to: Record<string, unknown>,
  transition: MotionTransition,
  delayMs: number,
  onUpdate: (values: Record<string, unknown>) => void,
  done: () => void,
): boolean {
  const target = el as AnimateElement;

  if (typeof target.animate !== "function") {
    return false;
  }

  const keys = [...new Set([...Object.keys(from), ...Object.keys(to)])];
  const hasOpacity = keys.includes("opacity");
  const hasTransform = keys.some((key) => key !== "opacity");
  const frames = [
    cssFrame(from, hasOpacity, hasTransform),
    cssFrame(to, hasOpacity, hasTransform),
  ];
  const durationMs = Math.max(0, transition.duration) * 1000;
  let animation: WaapiAnimation;

  try {
    animation = target.animate(frames, {
      duration: durationMs,
      delay: delayMs,
      easing: easingText(transition.easing),
      fill: "forwards",
    });
  } catch {
    return false;
  }

  let finished = false;
  let timer: ReturnType<typeof setTimeout> | null = null;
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
    } catch {
      // Cancellation after completion is best-effort.
    }

    done();
  };
  const cancel = () => {
    finished = true;

    if (timer !== null) {
      clearTimeout(timer);
    }

    try {
      animation.cancel?.();
    } catch {
      // Cancellation of a removed animation is best-effort.
    }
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

function animateWithFrames(
  el: Element,
  from: Record<string, unknown>,
  to: Record<string, unknown>,
  transition: MotionTransition,
  delayMs: number,
  onUpdate: (values: Record<string, unknown>) => void,
  done: () => void,
): void {
  const durationMs = Math.max(0, transition.duration) * 1000;
  const ease = easingFunction(transition.easing);
  let cancelled = false;
  let cancelTimer: (() => void) | null = null;
  let cancelFrame: (() => void) | null = null;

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

export function animateValues(
  el: Element,
  from: Record<string, unknown>,
  to: Record<string, unknown>,
  transition: MotionTransition,
  onUpdate: (values: Record<string, unknown>) => void,
  done: () => void,
): void {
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
