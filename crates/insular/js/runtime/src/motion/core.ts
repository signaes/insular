/**
 * Core motion runtime: mount declarative motion elements, drive enter and
 * gesture animations, and keep the serialized config on the element.
 *
 * @module
 */

import { animateValues, transitionFor, stopMotionAnimation } from "./driver.ts";
import type { MotionTransition } from "./driver.ts";
import { bindMotionGestures } from "./gesture.ts";
import { finishMotionPath, mountMotionPath, stopMotionPath } from "./path.ts";
import {
  applyMotionStyle,
  mergeValues,
  parseMotionConfig,
  prefersReducedMotion,
  resolveTarget,
} from "./style.ts";
import {
  createMotionState,
  hasMountedMotion,
  markMountedMotion,
  setMotionState,
  type MotionState,
} from "./state.ts";

const GESTURE_KEYS: Record<string, string> = {
  hover: "whileHover",
  focus: "whileFocus",
  tap: "whileTap",
};

const GESTURE_ORDER: readonly string[] = ["hover", "focus", "tap"];

function markReady(el: Element): void {
  el.setAttribute("data-insular-motion-ready", "");
}

function gestureTarget(state: MotionState): Record<string, unknown> {
  let target: Record<string, unknown> = { ...state.base };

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

function animateToTarget(
  el: Element,
  state: MotionState,
  target: Record<string, unknown>,
  transition: MotionTransition,
  done?: () => void,
): void {
  animateValues(
    el,
    { ...state.current },
    target,
    transition,
    (values) => {
      state.current = { ...values };
    },
    () => {
      state.current = { ...target };

      if (done) {
        done();
      } else {
        markReady(el);
      }
    },
  );
}

function onGesture(
  el: Element,
  state: MotionState,
  transition: MotionTransition,
  name: string,
  active: boolean,
): void {
  state.gestures[name] = active;
  animateToTarget(el, state, gestureTarget(state), transition);
}

function mountElement(el: Element, doc: Document): void {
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

    if (typeof finishMotionPath === "function") {
      finishMotionPath(el, config);
    }

    markReady(el);
    return;
  }

  let pending = 0;
  const complete = () => {
    pending -= 1;

    if (pending <= 0) {
      markReady(el);
    }
  };

  if (initial) {
    state.current = { ...initial };
    applyMotionStyle(el, state.current);
  } else {
    state.current = { ...state.base };
    applyMotionStyle(el, state.current);
  }

  const pathStarted =
    typeof mountMotionPath === "function" &&
    mountMotionPath(el, config, transition, complete);

  if (pathStarted) {
    pending += 1;
  }

  if (initial && animate) {
    pending += 1;
    animateToTarget(el, state, animate, transition, complete);
  }

  if (pending === 0) {
    markReady(el);
  }

  if (typeof bindMotionGestures === "function") {
    bindMotionGestures(el, config, (name, active) => {
      onGesture(el, state, transition, name, active);
    });
  }
}

export function mountMotion(scope: ParentNode = document): void {
  const elements: Element[] = [];
  const maybeElement = scope as unknown as Element;
  const matches =
    typeof maybeElement.matches === "function"
      ? maybeElement.matches.bind(maybeElement)
      : null;

  if (matches && matches("[data-insular-motion]")) {
    elements.push(maybeElement);
  }

  if (typeof scope.querySelectorAll !== "function") {
    return;
  }

  for (const node of Array.from(
    scope.querySelectorAll("[data-insular-motion]"),
  )) {
    elements.push(node);
  }

  for (const el of elements) {
    const doc = el.ownerDocument ?? document;

    mountElement(el, doc);
  }
}

export function unmountMotion(el: Element): void {
  stopMotionAnimation(el);

  if (typeof stopMotionPath === "function") {
    stopMotionPath(el);
  }
}
