/**
 * SVG path animation module: normalized stroke drawing and motion along a path.
 *
 * @module
 */

import {
  easingFunction,
  transitionDelayMs,
  type MotionTransition,
} from "./driver.ts";
import { springSettled, springStep } from "./spring.ts";
import { motionNumber, resolveTarget, scheduleMotionFrame } from "./style.ts";

type PathRange = { from: number; to: number };

type PathFollow = { path: string; from: number; to: number };

type PathChannel = {
  from: number;
  to: number;
  apply: (value: number) => void;
};

type PathAnimation = {
  cancel: () => void;
};

const SHAPE_TAGS = "path circle ellipse line polyline polygon rect".split(" ");

const activePaths = new WeakMap<Element, PathAnimation>();

/** Whether `path` is safe SVG path data accepted by `pathFollow`. */
export function isValidSvgPathData(path: string): boolean {
  const trimmed = path.trim();

  return (
    /^[Mm][MmZzLlHhVvCcSsQqTtAa0-9.,+\-eE \t\n\r\f]*$/.test(trimmed) &&
    /\d/.test(trimmed)
  );
}

function formatNumber(value: number): string {
  return value === 0 ? "0" : String(value);
}

function rangeValue(
  values: Record<string, unknown>,
  key: string,
  fallback: number,
): number | null {
  if (values[key] === undefined) {
    return fallback;
  }

  const value = motionNumber(values[key]);

  return value !== null && value >= 0 && value <= 1 ? value : null;
}

function pathRange(values: Record<string, unknown> | null): PathRange | null {
  if (!values) {
    return null;
  }

  const from = rangeValue(values, "from", 0);
  const to = rangeValue(values, "to", 1);

  if (from === null || to === null) {
    return null;
  }

  return { from, to };
}

function resolveDraw(config: Record<string, unknown>): PathRange | null {
  return pathRange(resolveTarget(config, "pathDraw"));
}

function resolveFollow(config: Record<string, unknown>): PathFollow | null {
  const values = resolveTarget(config, "pathFollow");
  const rawPath = values?.path;

  if (!values || typeof rawPath !== "string") {
    return null;
  }

  const path = rawPath.trim();

  if (!isValidSvgPathData(path)) {
    return null;
  }

  const range = pathRange(values);

  if (!range) {
    return null;
  }

  return { path, from: range.from, to: range.to };
}

function isShapeTag(el: Element): boolean {
  return SHAPE_TAGS.includes(el.tagName.toLowerCase());
}

function setStyleProperty(
  el: Element,
  camelName: string,
  cssName: string,
  value: string,
): void {
  const target = el as unknown as {
    readonly style?: Record<string, unknown>;
  };

  if (target.style && typeof target.style === "object") {
    target.style[camelName] = value;
    return;
  }

  const existing = el.getAttribute("style") ?? "";
  const kept = existing
    .split(";")
    .map((part) => part.trim())
    .filter((part) => part.length > 0 && !part.startsWith(`${cssName}:`));

  kept.push(`${cssName}:${value}`);
  el.setAttribute("style", kept.join(";"));
}

function setCustomProperty(el: Element, name: string, value: string): void {
  const target = el as unknown as {
    readonly style?: {
      setProperty?: (name: string, value: string) => void;
      [key: string]: unknown;
    };
  };

  if (target.style && typeof target.style === "object") {
    if (typeof target.style.setProperty === "function") {
      target.style.setProperty(name, value);
      return;
    }

    target.style[name] = value;
    return;
  }

  const existing = el.getAttribute("style") ?? "";
  const kept = existing
    .split(";")
    .map((part) => part.trim())
    .filter((part) => part.length > 0 && !part.startsWith(`${name}:`));

  kept.push(`${name}:${value}`);
  el.setAttribute("style", kept.join(";"));
}

function applyDrawInitial(el: Element, draw: PathRange): void {
  el.setAttribute("pathLength", "1");
  el.setAttribute("stroke-dasharray", "1");
  el.setAttribute("stroke-dashoffset", formatNumber(1 - draw.from));
  setCustomProperty(el, "--insular-motion-dash-to", formatNumber(1 - draw.to));
}

function applyFollowInitial(el: Element, follow: PathFollow): void {
  setStyleProperty(el, "offsetPath", "offset-path", `path('${follow.path}')`);
  setStyleProperty(
    el,
    "offsetDistance",
    "offset-distance",
    `${formatNumber(follow.from * 100)}%`,
  );
  setCustomProperty(
    el,
    "--insular-motion-path-to",
    `${formatNumber(follow.to * 100)}%`,
  );
}

function applyFollowValue(el: Element, value: number): void {
  setStyleProperty(
    el,
    "offsetDistance",
    "offset-distance",
    `${formatNumber(value)}%`,
  );
}

/** Apply the final path preset state without animating (reduced motion). */
export function finishMotionPath(
  el: Element,
  config: Record<string, unknown>,
): void {
  const draw = isShapeTag(el) ? resolveDraw(config) : null;
  const follow = resolveFollow(config);

  if (draw) {
    applyDrawInitial(el, draw);
    el.setAttribute("stroke-dashoffset", formatNumber(1 - draw.to));
  }

  if (follow) {
    applyFollowInitial(el, follow);
    applyFollowValue(el, follow.to * 100);
  }
}

/** Cancel an in-flight path animation for `el`. */
export function stopMotionPath(el: Element): void {
  const active = activePaths.get(el);

  if (!active) {
    return;
  }

  activePaths.delete(el);
  active.cancel();
}

/**
 * Start path preset animations for `el`; returns `true` when async work is
 * scheduled and `done` will be called on completion.
 */
export function mountMotionPath(
  el: Element,
  config: Record<string, unknown>,
  transition: MotionTransition,
  done: () => void,
): boolean {
  stopMotionPath(el);
  const draw = isShapeTag(el) ? resolveDraw(config) : null;
  const follow = resolveFollow(config);

  if (!draw && !follow) {
    return false;
  }

  const channels: PathChannel[] = [];

  if (draw) {
    applyDrawInitial(el, draw);
    channels.push({
      from: 1 - draw.from,
      to: 1 - draw.to,
      apply: (value) => {
        el.setAttribute("stroke-dashoffset", formatNumber(value));
      },
    });
  }

  if (follow) {
    applyFollowInitial(el, follow);
    channels.push({
      from: follow.from * 100,
      to: follow.to * 100,
      apply: (value) => {
        applyFollowValue(el, value);
      },
    });
  }

  if (channels.every((channel) => channel.from === channel.to)) {
    for (const channel of channels) {
      channel.apply(channel.to);
    }

    return false;
  }

  const delayMs = transitionDelayMs(el, transition);

  if (
    transition.type === "spring" &&
    typeof springStep === "function" &&
    typeof springSettled === "function"
  ) {
    return startSpring(el, channels, transition, delayMs, done);
  }

  const durationMs = Math.max(0, transition.duration) * 1000;

  if (durationMs <= 0 && delayMs <= 0) {
    for (const channel of channels) {
      channel.apply(channel.to);
    }

    return false;
  }

  return startTween(
    el,
    channels,
    durationMs,
    delayMs,
    easingFunction(transition.easing),
    done,
  );
}

function startTween(
  el: Element,
  channels: PathChannel[],
  durationMs: number,
  delayMs: number,
  ease: (progress: number) => number,
  done: () => void,
): boolean {
  let cancelled = false;
  let cancelTimer: (() => void) | null = null;
  let cancelFrame: (() => void) | null = null;

  const finish = () => {
    if (cancelled) {
      return;
    }

    cancelled = true;
    activePaths.delete(el);

    for (const channel of channels) {
      channel.apply(channel.to);
    }

    done();
  };
  const cancel = () => {
    cancelled = true;
    cancelTimer?.();
    cancelFrame?.();
  };

  activePaths.set(el, { cancel });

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
      const eased = ease(progress);

      for (const channel of channels) {
        channel.apply(channel.from + (channel.to - channel.from) * eased);
      }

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

  return true;
}

function startSpring(
  el: Element,
  channels: PathChannel[],
  transition: MotionTransition,
  delayMs: number,
  done: () => void,
): boolean {
  const params = {
    stiffness: transition.stiffness,
    damping: transition.damping,
    mass: transition.mass,
  };
  const states = channels.map((channel) => ({
    value: channel.from,
    velocity: 0,
    target: channel.to,
  }));
  let cancelled = false;
  let cancelTimer: (() => void) | null = null;
  let cancelFrame: (() => void) | null = null;

  const finish = () => {
    if (cancelled) {
      return;
    }

    cancelled = true;
    activePaths.delete(el);

    for (const channel of channels) {
      channel.apply(channel.to);
    }

    done();
  };
  const cancel = () => {
    cancelled = true;
    cancelTimer?.();
    cancelFrame?.();
  };

  activePaths.set(el, { cancel });

  const begin = () => {
    if (cancelled) {
      return;
    }

    let frame = 0;
    const dt = 0.016;
    const step = () => {
      if (cancelled) {
        return;
      }

      let allSettled = true;

      for (let index = 0; index < channels.length; index += 1) {
        states[index] = springStep(states[index], params, dt);
        channels[index].apply(states[index].value);

        if (!springSettled(states[index])) {
          allSettled = false;
        }
      }

      if (allSettled || frame >= 600) {
        finish();
        return;
      }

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

  return true;
}
