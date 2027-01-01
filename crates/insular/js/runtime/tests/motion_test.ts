/**
 * Tests for the declarative motion runtime.
 *
 * @module
 */

import { vi } from "vitest";
import { assertEquals } from "./assert.ts";
import {
  animateValues,
  easingFunction,
  interpolateValues,
  stopMotionAnimation,
  transitionDelayMs,
  transitionFor,
} from "../src/motion/driver.ts";
import { mountMotion, unmountMotion } from "../src/motion/core.ts";
import {
  applyMotionStyle,
  defaultMotionValue,
  mergeValues,
  motionStyle,
  parseMotionConfig,
  prefersReducedMotion,
  resolveTarget,
} from "../src/motion/style.ts";
import {
  springAnimate,
  springSettled,
  springStep,
} from "../src/motion/spring.ts";
import {
  exitMotionElement,
  installMotionExitHook,
} from "../src/motion/presence.ts";
import {
  finishMotionPath,
  isValidSvgPathData,
  mountMotionPath,
  stopMotionPath,
} from "../src/motion/path.ts";
import {
  h,
  isSvgTag,
  Motion,
  motionStyleId,
  motionVNode,
  setMotionStyleMode,
} from "../src/vdom.ts";
import { create, patchChildren } from "../src/diffpatch.ts";
import { MockDocument, MockElement, MockEvent } from "./dom-mock.ts";

type StyledElement = MockElement & {
  style?: {
    opacity?: string;
    transform?: string;
    offsetPath?: string;
    offsetDistance?: string;
  };
  animate?: (
    frames: Record<string, string>[],
    options: Record<string, unknown>,
  ) => unknown;
};

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asElement(el: MockElement): Element {
  return el as unknown as Element;
}

function setView(doc: MockDocument, reduced: boolean): void {
  (doc as unknown as { defaultView?: unknown }).defaultView = {
    matchMedia: (query: string) => ({ matches: reduced, media: query }),
  };
}

function styled(el: MockElement): StyledElement {
  const target = el as StyledElement;
  target.style = {
    opacity: "",
    transform: "",
    offsetPath: "",
    offsetDistance: "",
  };
  return target;
}

function motionDoc(
  attrs: Record<string, string>,
  options: { reduced?: boolean } = {},
): { doc: MockDocument; el: StyledElement } {
  const doc = new MockDocument();
  setView(doc, options.reduced ?? false);
  const el = styled(doc.createElement("div"));
  for (const [name, value] of Object.entries(attrs)) {
    el.setAttribute(name, value);
  }
  doc.body.appendChild(el);
  return { doc, el };
}

function configAttr(config: Record<string, unknown>): string {
  return JSON.stringify(config);
}

test("Motion is exported and h(Motion) builds the underlying element", () => {
  assertEquals(typeof Motion, "function");
  const node = h(
    Motion,
    {
      as: "span",
      initial: { opacity: 0, y: 12 },
      animate: { opacity: 1, y: 0 },
      transition: { duration: 0.3, easing: "ease-out" },
      class: "card",
      style: "color: red",
    },
    "Hi",
  );

  assertEquals(node.kind, "element");
  assertEquals(node.tag, "span");
  assertEquals(
    node.props["data-insular-motion"],
    '{"animate":{"opacity":1,"y":0},"initial":{"opacity":0,"y":12},"transition":{"duration":0.3,"easing":"ease-out"}}',
  );
  assertEquals(node.props["data-insular-motion-style"], "c3952f86f8247468");
  assertEquals(node.props.style, "color: red");
  assertEquals(node.props.class, "card");
  assertEquals(node.children.length, 1);

  const inline = motionVNode(
    {
      as: "span",
      initial: { opacity: 0, y: 12 },
      animate: { opacity: 1, y: 0 },
      class: "card",
      style: "color: red",
    },
    "Hi",
    "inline",
  );
  assertEquals(inline.props["data-insular-motion-style"], undefined);
  assertEquals(
    inline.props.style,
    "opacity:0;transform:translateY(12px); color: red",
  );
});

test("motionVNode forwards only the shared motion attribute whitelist", () => {
  const node = h(
    Motion,
    {
      as: "a",
      href: "/x",
      title: "t",
      id: "hero",
      class: "card",
      style: "color: red",
      "data-x": "1",
      "aria-label": "Hi",
      initial: { opacity: 0 },
    },
    "Hi",
  );

  assertEquals(node.tag, "a");
  assertEquals(node.props.href, undefined);
  assertEquals(node.props.title, undefined);
  assertEquals(node.props.id, "hero");
  assertEquals(node.props.class, "card");
  assertEquals(node.props["data-x"], "1");
  assertEquals(node.props["aria-label"], "Hi");
  assertEquals(node.props.style, "color: red");
  assertEquals(node.props["data-insular-motion-style"], "9e40c58ddc60b42c");
  assertEquals(node.props["data-insular-motion"], '{"initial":{"opacity":0}}');
});

test("motionVNode keeps key as VNode metadata and never renders it as an attribute", () => {
  const node = motionVNode({ key: "panel-1", class: "panel" });
  assertEquals(node.key, "panel-1");

  const doc = new MockDocument();
  const element = create(node, asDoc(doc)) as unknown as MockElement;
  assertEquals(element.getAttribute("key"), null);
  assertEquals(element.getAttribute("class"), "panel");
});

test("motionVNode falls back to div for unsafe tags and handles variants", () => {
  const fallback = motionVNode({ as: "script", initial: "hidden" });
  assertEquals(fallback.tag, "div");
  assertEquals(fallback.props["data-insular-motion"], '{"initial":"hidden"}');

  const variant = motionVNode({
    variants: { hidden: { opacity: 0, scale: 0.5 }, shown: { opacity: 1 } },
    initial: "hidden",
    animate: ["hidden", "shown"],
    whileHover: "shown",
    exit: false,
    class: ["panel", false, "open"],
  });
  assertEquals(variant.props["data-insular-motion"], stableConfig());
  assertEquals(variant.props["data-insular-motion-style"], "6ad528bd10c21105");
  assertEquals(variant.props.style, undefined);
  assertEquals(variant.props.class, "panel open");

  const custom = motionVNode({ as: "my-card", initial: { x: 1, rotate: 45 } });
  assertEquals(custom.tag, "my-card");
  assertEquals(custom.props["data-insular-motion-style"], "0118f9fd649f2fb8");
  assertEquals(custom.props.style, undefined);

  const nulls = motionVNode({ as: 7, initial: null, style: true });
  assertEquals(nulls.tag, "div");
  assertEquals(nulls.props["data-insular-motion"], undefined);
  assertEquals(nulls.props.style, "");
});

function stableConfig(): string {
  return '{"animate":["hidden","shown"],"initial":"hidden","variants":{"hidden":{"opacity":0,"scale":0.5},"shown":{"opacity":1}},"whileHover":"shown"}';
}

test("setMotionStyleMode changes the default client delivery mode", () => {
  try {
    setMotionStyleMode("inline");
    const inline = h(Motion, { initial: { opacity: 0 } }, "Hi");
    assertEquals(inline.kind, "element");
    if (inline.kind === "element") {
      assertEquals(inline.props.style, "opacity:0");
      assertEquals(inline.props["data-insular-motion-style"], undefined);
    }

    setMotionStyleMode("stylesheet");
    const stylesheet = h(Motion, { initial: { opacity: 0 } }, "Hi");
    if (stylesheet.kind === "element") {
      assertEquals(stylesheet.props.style, undefined);
      assertEquals(
        stylesheet.props["data-insular-motion-style"],
        "9e40c58ddc60b42c",
      );
    }
  } finally {
    setMotionStyleMode("stylesheet");
  }
});

test("motionStyleId matches Rust FNV-1a 64 vectors", () => {
  assertEquals(motionStyleId(""), "cbf29ce484222325");
  assertEquals(motionStyleId("a"), "af63dc4c8601ec8c");
  assertEquals(motionStyleId("foobar"), "85944171f73967e8");
  assertEquals(motionStyleId("opacity:0"), "9e40c58ddc60b42c");
});

test("motion style helpers cover values, defaults and style application", () => {
  assertEquals(defaultMotionValue("opacity"), 1);
  assertEquals(defaultMotionValue("scaleX"), 1);
  assertEquals(defaultMotionValue("x"), 0);
  assertEquals(mergeValues({ opacity: 1 }, { scale: 2 }), {
    opacity: 1,
    scale: 2,
  });
  assertEquals(mergeValues({ opacity: 1 }, null), { opacity: 1 });
  assertEquals(motionStyle({ opacity: 0 }), "opacity:0");
  assertEquals(
    motionStyle({ x: 1, y: 2, scale: 3, scaleX: 4, scaleY: 5, rotate: 6 }),
    "transform:translateX(1px) translateY(2px) scale(3) scaleX(4) scaleY(5) rotate(6deg)",
  );
  assertEquals(motionStyle({ opacity: NaN, x: Infinity }), null);

  const doc = new MockDocument();
  const plain = doc.createElement("div");
  applyMotionStyle(asElement(plain), { opacity: 0.5, y: 4 });
  assertEquals(
    plain.getAttribute("style"),
    "opacity:0.5;transform:translateY(4px)",
  );
  applyMotionStyle(asElement(plain), {});
  assertEquals(plain.getAttribute("style"), null);

  const styledEl = styled(doc.createElement("div"));
  applyMotionStyle(asElement(styledEl), { opacity: 0.25, x: 3 });
  assertEquals(styledEl.style?.opacity, "0.25");
  assertEquals(styledEl.style?.transform, "translateX(3px)");
  applyMotionStyle(asElement(styledEl), {});
  assertEquals(styledEl.style?.opacity, "");
  assertEquals(styledEl.style?.transform, "");
});

test("resolveTarget covers maps, variant names, arrays and invalid values", () => {
  const config = {
    variants: { a: { opacity: 0 }, b: { opacity: 1, x: 2 } },
    initial: "a",
    animate: ["a", "b", 3, "missing"],
    direct: { scale: 2 },
    bad: 4,
  };
  assertEquals(resolveTarget(config, "initial"), { opacity: 0 });
  assertEquals(resolveTarget(config, "animate"), { opacity: 1, x: 2 });
  assertEquals(resolveTarget(config, "direct"), { scale: 2 });
  assertEquals(resolveTarget(config, "bad"), null);
  assertEquals(resolveTarget({ variants: "x", initial: "a" }, "initial"), null);
  assertEquals(
    resolveTarget({ variants: { a: 1 }, initial: "a" }, "initial"),
    null,
  );
  assertEquals(resolveTarget({ animate: [1, "missing"] }, "animate"), null);
  assertEquals(resolveTarget({ animate: [] }, "animate"), null);
  assertEquals(
    resolveTarget({ animate: "missing", variants: { a: {} } }, "animate"),
    null,
  );
  assertEquals(resolveTarget({ animate: "missing" }, "animate"), null);
});

test("parseMotionConfig validates JSON and prefersReducedMotion reads matchMedia", () => {
  const doc = new MockDocument();
  setView(doc, true);
  assertEquals(prefersReducedMotion(asDoc(doc)), true);
  setView(doc, false);
  assertEquals(prefersReducedMotion(asDoc(doc)), false);
  const bare = new MockDocument();
  assertEquals(prefersReducedMotion(asDoc(bare)), false);

  const el = doc.createElement("div");
  assertEquals(parseMotionConfig(asElement(el)), null);
  el.setAttribute("data-insular-motion", "not json");
  assertEquals(parseMotionConfig(asElement(el)), null);
  el.setAttribute("data-insular-motion", "[]");
  assertEquals(parseMotionConfig(asElement(el)), null);
  el.setAttribute("data-insular-motion", '{"initial":{"opacity":0}}');
  assertEquals(parseMotionConfig(asElement(el)), { initial: { opacity: 0 } });
});

test("transitionFor parses tween, spring, delay and stagger defaults", () => {
  assertEquals(transitionFor({}), {
    type: "tween",
    duration: 0.3,
    easing: "ease-out",
    delay: 0,
    stagger: 0,
    stiffness: 100,
    damping: 10,
    mass: 1,
  });
  assertEquals(
    transitionFor({
      transition: {
        type: "spring",
        stiffness: 200,
        damping: 20,
        mass: 2,
        delay: 0.1,
        stagger: 0.05,
        duration: "bad",
        easing: "linear",
      },
    }),
    {
      type: "spring",
      duration: 0.3,
      easing: "linear",
      delay: 0.1,
      stagger: 0.05,
      stiffness: 200,
      damping: 20,
      mass: 2,
    },
  );
  assertEquals(transitionFor({ transition: "bad" }).type, "tween");
  assertEquals(transitionFor({ transition: { damping: 4 } }).type, "spring");
  assertEquals(transitionFor({ transition: { mass: 2 } }).type, "spring");
  assertEquals(transitionFor({ transition: { stiffness: 2 } }).type, "spring");
});

test("easingFunction covers named, bezier array and fallback easings", () => {
  for (const name of [
    "linear",
    "ease",
    "ease-in",
    "ease-out",
    "ease-in-out",
    "unknown",
  ]) {
    const fn = easingFunction(name);
    assertEquals(fn(0), 0, name);
    assertEquals(Math.round(fn(1) * 1000) / 1000, 1, name);
  }
  const bezier = easingFunction([0.25, 0.1, 0.25, 1]);
  assertEquals(bezier(0), 0);
  assertEquals(Math.round(bezier(1) * 1000) / 1000, 1);
  const flat = easingFunction([0, 0, 1, 1]);
  assertEquals(Math.abs(flat(0.5) - 0.5) < 0.01, true);
  assertEquals(easingFunction(12)(1), 1);
  assertEquals(easingFunction([1, 2, 3])(1), 1);
});

test("interpolateValues merges keys and falls back to defaults", () => {
  assertEquals(interpolateValues({ opacity: 0, y: 10 }, { opacity: 1 }, 0.5), {
    opacity: 0.5,
    y: 5,
  });
  assertEquals(interpolateValues({}, { scale: 2 }, 0.5), { scale: 1.5 });
  assertEquals(interpolateValues({ x: "bad" }, { x: 4 }, 0.5), { x: 2 });
});

test("transitionDelayMs applies delay and sibling stagger", () => {
  const doc = new MockDocument();
  const parent = doc.createElement("div");
  const first = doc.createElement("div");
  const second = doc.createElement("div");
  const third = styled(doc.createElement("div"));
  first.setAttribute("data-insular-motion", "{}");
  second.setAttribute("data-insular-motion", "{}");
  third.setAttribute("data-insular-motion", "{}");
  parent.appendChild(first);
  parent.appendChild(second);
  parent.appendChild(third);
  const transition = transitionFor({
    transition: { delay: 0.1, stagger: 0.05 },
  });
  assertEquals(transitionDelayMs(asElement(first), transition), 100);
  assertEquals(transitionDelayMs(asElement(second), transition), 150);
  assertEquals(transitionDelayMs(asElement(third), transition), 200);
  assertEquals(
    transitionDelayMs(
      asElement(first),
      transitionFor({ transition: { delay: -1 } }),
    ),
    0,
  );

  const orphan = styled(doc.createElement("div"));
  orphan.parentElement = { children: [] } as unknown as MockElement;
  assertEquals(transitionDelayMs(asElement(orphan), transitionForm(0.05)), 0);
});

function transitionForm(stagger: number) {
  return transitionFor({ transition: { stagger } });
}

test("stopMotionAnimation handles no active work", () => {
  const doc = new MockDocument();
  const el = styled(doc.createElement("div"));
  stopMotionAnimation(asElement(el));
});

test("animateValues uses WAAPI when available and finishes to the target", async () => {
  const doc = new MockDocument();
  setView(doc, false);
  const el = styled(doc.createElement("div"));
  doc.body.appendChild(el);
  let capturedFrames: Record<string, string>[] = [];
  let capturedOptions: Record<string, unknown> = {};
  let resolveFinished: (() => void) | null = null;
  let canceled = 0;
  el.animate = (frames, options) => {
    capturedFrames = frames;
    capturedOptions = options;
    return {
      cancel: () => {
        canceled += 1;
      },
      finished: new Promise<void>((resolve) => {
        resolveFinished = resolve;
      }),
    };
  };
  const updates: Record<string, unknown>[] = [];
  let done = 0;
  animateValues(
    asElement(el),
    { opacity: 0, y: 10 },
    { opacity: 1, y: 0 },
    transitionFor({
      transition: { duration: 0.2, easing: [0.1, 0.2, 0.3, 0.4] },
    }),
    (values) => updates.push(values),
    () => {
      done += 1;
    },
  );
  assertEquals(capturedFrames[0].opacity, "0");
  assertEquals(capturedFrames[0].transform, "translateY(10px)");
  assertEquals(capturedFrames[1].transform, "translateY(0px)");
  assertEquals(capturedOptions.duration, 200);
  assertEquals(capturedOptions.easing, "cubic-bezier(0.1,0.2,0.3,0.4)");
  assertEquals(capturedOptions.fill, "forwards");
  const finish = resolveFinished as (() => void) | null;
  finish?.();
  await Promise.resolve();
  await Promise.resolve();
  assertEquals(done, 1);
  assertEquals(canceled >= 1, true);
  assertEquals(updates.length, 1);
  assertEquals(el.style?.opacity, "1");
});

test("animateValues falls back when WAAPI throws or has no finish channel", async () => {
  const doc = new MockDocument();
  setView(doc, false);
  const el = styled(doc.createElement("div"));
  doc.body.appendChild(el);
  el.animate = () => {
    throw new Error("unsupported");
  };
  vi.useFakeTimers();
  try {
    let done = 0;
    animateValues(
      asElement(el),
      { opacity: 0 },
      { opacity: 1 },
      transitionFor({ transition: { duration: 0 } }),
      () => {},
      () => {
        done += 1;
      },
    );
    assertEquals(done, 1);
    assertEquals(el.style?.opacity, "1");
  } finally {
    vi.useRealTimers();
  }

  const timerEl = styled(doc.createElement("div"));
  doc.body.appendChild(timerEl);
  timerEl.animate = () => ({});
  vi.useFakeTimers();
  try {
    let done = 0;
    animateValues(
      asElement(timerEl),
      { opacity: 0 },
      { opacity: 1 },
      transitionFor({ transition: { duration: 0.05, delay: 0 } }),
      () => {},
      () => {
        done += 1;
      },
    );
    vi.advanceTimersByTime(50);
    assertEquals(done, 1);
    assertEquals(timerEl.style?.opacity, "1");
  } finally {
    vi.useRealTimers();
  }

  const cancelEl = styled(doc.createElement("div"));
  doc.body.appendChild(cancelEl);
  cancelEl.animate = () => ({});
  vi.useFakeTimers();
  try {
    animateValues(
      asElement(cancelEl),
      { opacity: 0 },
      { opacity: 1 },
      transitionFor({ transition: { duration: 0.05 } }),
      () => {},
      () => {},
    );
    stopMotionAnimation(asElement(cancelEl));
    vi.advanceTimersByTime(100);
    assertEquals(cancelEl.style?.opacity, "");
  } finally {
    vi.useRealTimers();
  }
});

test("animateValues WAAPI supports finish listeners", async () => {
  const doc = new MockDocument();
  setView(doc, false);
  const el = styled(doc.createElement("div"));
  doc.body.appendChild(el);
  let listener: (() => void) | null = null;
  el.animate = () => ({
    addEventListener: (_type: string, callback: () => void) => {
      listener = callback;
    },
  });
  let done = 0;
  animateValues(
    asElement(el),
    { opacity: 0 },
    { opacity: 1 },
    transitionFor({ transition: { duration: 0.1 } }),
    () => {},
    () => {
      done += 1;
    },
  );
  const trigger = listener as unknown as (() => void) | null;
  trigger?.();
  trigger?.();
  assertEquals(done, 1);
});

test("animateValues frame driver interpolates style over time and cancels", () => {
  const doc = new MockDocument();
  setView(doc, false);
  const el = styled(doc.createElement("div"));
  doc.body.appendChild(el);
  vi.useFakeTimers();
  try {
    const seen: string[] = [];
    let done = 0;
    animateValues(
      asElement(el),
      { opacity: 0, y: 10 },
      { opacity: 1, y: 0 },
      transitionFor({
        transition: { duration: 0.032, delay: 0.01, easing: "linear" },
      }),
      (values) => {
        seen.push(String(values.opacity));
      },
      () => {
        done += 1;
      },
    );
    vi.advanceTimersByTime(10);
    assertEquals(seen.length, 1);
    vi.advanceTimersByTime(16);
    assertEquals(seen.length >= 2, true);
    vi.advanceTimersByTime(100);
    assertEquals(done, 1);
    assertEquals(el.style?.opacity, "1");
    assertEquals(el.style?.transform, "translateY(0px)");

    const cancelled = styled(doc.createElement("div"));
    doc.body.appendChild(cancelled);
    let cancelledDone = 0;
    animateValues(
      asElement(cancelled),
      { opacity: 0 },
      { opacity: 1 },
      transitionFor({ transition: { duration: 0.1, delay: 0.01 } }),
      () => {},
      () => {
        cancelledDone += 1;
      },
    );
    vi.advanceTimersByTime(5);
    stopMotionAnimation(asElement(cancelled));
    vi.advanceTimersByTime(200);
    assertEquals(cancelledDone, 0);
  } finally {
    vi.useRealTimers();
  }
});

test("springStep converges, settles and springAnimate completes", () => {
  let state = { value: 0, velocity: 0, target: 1 };
  const params = { stiffness: 100, damping: 10, mass: 1 };
  assertEquals(springSettled(state), false);
  for (let i = 0; i < 500; i += 1) {
    state = springStep(state, params, 0.016);
  }
  assertEquals(springSettled(state), true);
  assertEquals(Math.abs(state.value - 1) < 0.01, true);

  const doc = new MockDocument();
  setView(doc, false);
  const el = styled(doc.createElement("div"));
  doc.body.appendChild(el);
  vi.useFakeTimers();
  try {
    let done = 0;
    springAnimate(
      asElement(el),
      { opacity: 0, y: 10 },
      { opacity: 1, y: 0 },
      transitionFor({
        transition: { type: "spring", stiffness: 150, damping: 15 },
      }),
      0,
      () => {},
      () => {
        done += 1;
      },
    );
    vi.advanceTimersByTime(2000);
    assertEquals(done, 1);
    assertEquals(el.style?.opacity, "1");
    assertEquals(el.style?.transform, "translateY(0px)");
  } finally {
    vi.useRealTimers();
  }
});

test("springAnimate handles empty keys, delay and cancellation", () => {
  const doc = new MockDocument();
  setView(doc, false);
  const el = styled(doc.createElement("div"));
  doc.body.appendChild(el);
  vi.useFakeTimers();
  try {
    let done = 0;
    springAnimate(
      asElement(el),
      {},
      {},
      transitionFor({ transition: { type: "spring" } }),
      0,
      () => {},
      () => {
        done += 1;
      },
    );
    assertEquals(done, 1);

    let delayedDone = 0;
    springAnimate(
      asElement(el),
      { opacity: 0 },
      { opacity: 1 },
      transitionFor({ transition: { type: "spring" } }),
      10,
      () => {},
      () => {
        delayedDone += 1;
      },
    );
    vi.advanceTimersByTime(5);
    stopMotionAnimation(asElement(el));
    vi.advanceTimersByTime(1000);
    assertEquals(delayedDone, 0);

    const late = styled(doc.createElement("div"));
    doc.body.appendChild(late);
    let lateDone = 0;
    springAnimate(
      asElement(late),
      { opacity: 0 },
      { opacity: 1 },
      transitionFor({ transition: { type: "spring" } }),
      10,
      () => {},
      () => {
        lateDone += 1;
      },
    );
    vi.advanceTimersByTime(2000);
    assertEquals(lateDone, 1);
  } finally {
    vi.useRealTimers();
  }
});

test("springAnimate caps the frame count for unconverged springs", () => {
  const doc = new MockDocument();
  setView(doc, false);
  const el = styled(doc.createElement("div"));
  doc.body.appendChild(el);
  vi.useFakeTimers();
  try {
    let done = 0;
    springAnimate(
      asElement(el),
      { x: 0 },
      { x: 1000 },
      {
        ...transitionFor({ transition: { type: "spring" } }),
        stiffness: 0,
        damping: 0,
        mass: 1,
      },
      0,
      () => {},
      () => {
        done += 1;
      },
    );
    vi.advanceTimersByTime(1000);
    assertEquals(done, 0);
    vi.advanceTimersByTime(10000);
    assertEquals(done, 1);
  } finally {
    vi.useRealTimers();
  }
});

test("animateValues dispatches to spring only when a spring transition requests it", () => {
  const doc = new MockDocument();
  setView(doc, false);
  const el = styled(doc.createElement("div"));
  doc.body.appendChild(el);
  vi.useFakeTimers();
  try {
    let done = 0;
    animateValues(
      asElement(el),
      { opacity: 0 },
      { opacity: 1 },
      transitionFor({
        transition: { type: "spring", stiffness: 200, damping: 20 },
      }),
      () => {},
      () => {
        done += 1;
      },
    );
    vi.advanceTimersByTime(2000);
    assertEquals(done, 1);
  } finally {
    vi.useRealTimers();
  }
});

test("mountMotion applies initial declarations inline for stylesheet fragments", () => {
  const doc = new MockDocument();
  setView(doc, false);
  const path = styled(doc.createElement("path"));
  path.setAttribute("data-insular-motion-style", "a2519a46dcb71220");
  path.setAttribute(
    "data-insular-motion",
    configAttr({
      initial: { opacity: 0 },
      pathDraw: { from: 0.25, to: 0.75 },
      transition: { duration: 1, delay: 10 },
    }),
  );
  doc.body.appendChild(path);
  const follow = styled(doc.createElement("div"));
  follow.setAttribute("data-insular-motion-style", "9e640aded203be1c");
  follow.setAttribute(
    "data-insular-motion",
    configAttr({
      pathFollow: { path: "M0 0 L10 0", from: 0.5, to: 0.75 },
      transition: { duration: 1, delay: 10 },
    }),
  );
  doc.body.appendChild(follow);
  vi.useFakeTimers();
  try {
    mountMotion(asDoc(doc));
    assertEquals(path.style?.opacity, "0");
    assertEquals(path.style?.transform, "");
    assertEquals(
      path.style?.["--insular-motion-dash-to" as keyof typeof path.style],
      "0.25",
    );
    assertEquals(path.getAttribute("stroke-dashoffset"), "0.75");
    assertEquals(follow.style?.offsetPath, "path('M0 0 L10 0')");
    assertEquals(follow.style?.offsetDistance, "50%");
    assertEquals(
      follow.style?.["--insular-motion-path-to" as keyof typeof follow.style],
      "75%",
    );
  } finally {
    vi.useRealTimers();
  }

  const setPropertyDoc = new MockDocument();
  setView(setPropertyDoc, false);
  const propertyEl = setPropertyDoc.createElement("path");
  const declarations = new Map<string, string>();
  (propertyEl as unknown as { style: Record<string, unknown> }).style = {
    setProperty: (name: string, value: string) => {
      declarations.set(name, value);
    },
  };
  propertyEl.setAttribute(
    "data-insular-motion",
    configAttr({ pathDraw: { from: 0, to: 0.5 }, transition: { duration: 0 } }),
  );
  setPropertyDoc.body.appendChild(propertyEl);
  mountMotion(asDoc(setPropertyDoc));
  assertEquals(declarations.get("--insular-motion-dash-to"), "0.5");

  const plainDoc = new MockDocument();
  setView(plainDoc, false);
  const plain = plainDoc.createElement("path");
  plain.setAttribute(
    "data-insular-motion",
    configAttr({ pathDraw: { from: 0, to: 0.5 }, transition: { duration: 0 } }),
  );
  plainDoc.body.appendChild(plain);
  mountMotion(asDoc(plainDoc));
  assertEquals(plain.getAttribute("style"), "--insular-motion-dash-to:0.5");
});

test("mountMotion plays enter animation, gestures and reduced motion", () => {
  const { doc, el } = motionDoc({
    "data-insular-motion": configAttr({
      initial: { opacity: 0, y: 12 },
      animate: { opacity: 1, y: 0 },
      transition: { duration: 0 },
      whileHover: { scale: 1.1 },
      whileTap: { scale: 0.9 },
      whileFocus: { rotate: 2 },
    }),
  });
  vi.useFakeTimers();
  try {
    mountMotion(asDoc(doc));
    assertEquals(el.getAttribute("data-insular-motion-ready"), "");
    assertEquals(el.style?.opacity, "1");
    assertEquals(el.style?.transform, "translateY(0px)");

    el.dispatchEvent(new MockEvent("pointerenter"));
    vi.advanceTimersByTime(100);
    assertEquals(el.style?.transform, "translateY(0px) scale(1.1)");

    el.dispatchEvent(new MockEvent("pointerdown"));
    vi.advanceTimersByTime(100);
    assertEquals(el.style?.transform, "translateY(0px) scale(0.9)");

    el.dispatchEvent(new MockEvent("pointerup"));
    vi.advanceTimersByTime(100);
    assertEquals(el.style?.transform, "translateY(0px) scale(1.1)");

    el.dispatchEvent(new MockEvent("pointerleave"));
    vi.advanceTimersByTime(100);
    assertEquals(el.style?.transform, "translateY(0px)");

    el.dispatchEvent(new MockEvent("focus"));
    vi.advanceTimersByTime(100);
    assertEquals(el.style?.transform, "translateY(0px) rotate(2deg)");

    el.dispatchEvent(new MockEvent("blur"));
    vi.advanceTimersByTime(100);
    assertEquals(el.style?.transform, "translateY(0px)");

    // Mounting twice is idempotent.
    mountMotion(asDoc(doc));

    // Scoped mount sees the element itself.
    const scoped = motionDoc({
      "data-insular-motion": configAttr({
        animate: { opacity: 0.5 },
        transition: { duration: 0 },
      }),
    });
    mountMotion(asElement(scoped.el));
    assertEquals(scoped.el.style?.opacity, "0.5");
  } finally {
    vi.useRealTimers();
  }
});

test("mountMotion honors reduced motion and invalid config errors", () => {
  const { doc, el } = motionDoc(
    {
      "data-insular-motion": configAttr({
        initial: { opacity: 0, y: 20 },
        animate: { opacity: 0.8, y: 0 },
        whileHover: { scale: 2 },
        transition: { duration: 0.2 },
      }),
    },
    { reduced: true },
  );
  mountMotion(asDoc(doc));
  assertEquals(el.getAttribute("data-insular-motion-ready"), "");
  assertEquals(el.style?.opacity, "0.8");
  assertEquals(el.style?.transform, "translateY(0px)");
  el.dispatchEvent(new MockEvent("pointerenter"));
  assertEquals(el.style?.opacity, "0.8");

  const errors: string[] = [];
  const original = console.error;
  console.error = (...args: unknown[]) => {
    errors.push(args.map(String).join(" "));
  };
  try {
    const bad = motionDoc({ "data-insular-motion": "not-json" });
    mountMotion(asDoc(bad.doc));
    mountMotion(asDoc(bad.doc));
  } finally {
    console.error = original;
  }
  assertEquals(errors.length >= 1, true);
});

test("mountMotion animates between initial and animate targets when duration is set", () => {
  const { doc, el } = motionDoc({
    "data-insular-motion": configAttr({
      initial: { opacity: 0 },
      animate: { opacity: 1 },
      transition: { duration: 0.032 },
    }),
  });
  vi.useFakeTimers();
  try {
    mountMotion(asDoc(doc));
    vi.advanceTimersByTime(100);
    assertEquals(el.style?.opacity, "1");
    assertEquals(el.getAttribute("data-insular-motion-ready"), "");
    unmountMotion(asElement(el));
  } finally {
    vi.useRealTimers();
  }
});

test("unmountMotion stops active work", () => {
  const { doc, el } = motionDoc({
    "data-insular-motion": configAttr({
      initial: { opacity: 0 },
      animate: { opacity: 1 },
      transition: { duration: 1 },
    }),
  });
  vi.useFakeTimers();
  try {
    mountMotion(asDoc(doc));
    unmountMotion(asElement(el));
    vi.advanceTimersByTime(2000);
  } finally {
    vi.useRealTimers();
  }
});

test("mountMotion with no initial applies the animate target immediately", () => {
  const { doc, el } = motionDoc({
    "data-insular-motion": configAttr({
      animate: { opacity: 0.5 },
      transition: { duration: 1 },
    }),
  });
  mountMotion(asDoc(doc));
  assertEquals(el.style?.opacity, "0.5");
  assertEquals(el.getAttribute("data-insular-motion-ready"), "");
});

test("exit hook animates out and removes, honoring reduced motion and missing exits", () => {
  const { doc, el } = motionDoc({
    "data-insular-motion": configAttr({
      initial: { opacity: 0 },
      animate: { opacity: 1 },
      exit: { opacity: 0 },
      transition: { duration: 0 },
    }),
  });
  installMotionExitHook();
  vi.useFakeTimers();
  try {
    const handled = exitMotionElement(asElement(el));
    assertEquals(handled, true);
    vi.advanceTimersByTime(100);
    assertEquals(el.parentNode, null);

    const noExit = motionDoc({
      "data-insular-motion": configAttr({ animate: { opacity: 1 } }),
    }).el;
    assertEquals(exitMotionElement(asElement(noExit)), false);

    const badExit = motionDoc({
      "data-insular-motion": configAttr({
        exit: "missing",
        variants: { other: { opacity: 0 } },
      }),
    }).el;
    assertEquals(exitMotionElement(asElement(badExit)), false);

    const noAttr = doc.createElement("div");
    assertEquals(exitMotionElement(asElement(noAttr)), false);

    const reduced = motionDoc(
      {
        "data-insular-motion": configAttr({ exit: { opacity: 0 } }),
      },
      { reduced: true },
    ).el;
    assertEquals(exitMotionElement(asElement(reduced)), false);
  } finally {
    vi.useRealTimers();
  }
});

test("motion exit hook marks handled exits and ignores plain elements", () => {
  const { el } = motionDoc({
    "data-insular-motion": configAttr({
      initial: { opacity: 0 },
      animate: { opacity: 1 },
      exit: { opacity: 0 },
      transition: { duration: 0 },
    }),
  });
  installMotionExitHook();
  vi.useFakeTimers();
  try {
    const hook = (
      globalThis as unknown as {
        __insularMotionExit?: (el: Element) => boolean;
      }
    ).__insularMotionExit;
    assertEquals(typeof hook, "function");
    assertEquals(hook?.(asElement(el)), true);
    assertEquals(el.getAttribute("data-insular-motion-exiting"), "");

    const plain = motionDoc({}).doc.createElement("span");
    assertEquals(hook?.(asElement(plain)), false);
    assertEquals(plain.getAttribute("data-insular-motion-exiting"), null);
    vi.advanceTimersByTime(100);
  } finally {
    vi.useRealTimers();
    delete (globalThis as unknown as { __insularMotionExit?: unknown })
      .__insularMotionExit;
  }
});

test("diffpatch defers removal of motion exits and ignores exiting nodes", () => {
  const doc = new MockDocument();
  setView(doc, false);
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const oldVNode = h(
    Motion,
    { exit: { opacity: 0 }, transition: { duration: 0.05 } },
    "bye",
  );
  const oldNode = create(oldVNode, asDoc(doc)) as unknown as MockElement;
  root.appendChild(oldNode);
  installMotionExitHook();
  vi.useFakeTimers();
  try {
    patchChildren(
      asElement(root),
      [h("span", {}, "next")],
      [oldVNode],
      asDoc(doc),
    );
    assertEquals(oldNode.getAttribute("data-insular-motion-exiting"), "");
    assertEquals(root.childNodes.length, 2);

    // A second patch ignores the exiting node while inserting the live child.
    patchChildren(
      asElement(root),
      [h("span", {}, "two")],
      [h("span", {}, "next")],
      asDoc(doc),
    );
    vi.advanceTimersByTime(100);
    assertEquals(oldNode.parentNode, null);
    assertEquals(root.textContent, "two");
  } finally {
    vi.useRealTimers();
    delete (globalThis as unknown as { __insularMotionExit?: unknown })
      .__insularMotionExit;
  }
});

test("diffpatch removes exiting motion nodes immediately when no hook is installed", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const oldVNode = h(Motion, {
    exit: { opacity: 0 },
    transition: { duration: 0 },
  });
  const oldNode = create(oldVNode, asDoc(doc)) as unknown as MockElement;
  root.appendChild(oldNode);
  patchChildren(asElement(root), [], [oldVNode], asDoc(doc));
  assertEquals(oldNode.parentNode, null);
});

test("diffpatch ignores a throwing motion exit hook and removes the node", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const oldVNode = h(Motion, { exit: { opacity: 0 } });
  const oldNode = create(oldVNode, asDoc(doc)) as unknown as MockElement;
  root.appendChild(oldNode);
  (
    globalThis as unknown as { __insularMotionExit?: unknown }
  ).__insularMotionExit = () => {
    throw new Error("boom");
  };
  patchChildren(asElement(root), [], [oldVNode], asDoc(doc));
  assertEquals(oldNode.parentNode, null);
  delete (globalThis as unknown as { __insularMotionExit?: unknown })
    .__insularMotionExit;
});

test("diffpatch leaves non-motion nodes untouched with exit hook installed", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const oldVNode = h("p", {}, "bye");
  const oldNode = create(oldVNode, asDoc(doc)) as unknown as MockElement;
  root.appendChild(oldNode);
  installMotionExitHook();
  try {
    patchChildren(asElement(root), [], [oldVNode], asDoc(doc));
    assertEquals(oldNode.parentNode, null);
  } finally {
    delete (globalThis as unknown as { __insularMotionExit?: unknown })
      .__insularMotionExit;
  }
});

test("motionVNode supports svg targets, svg attributes and path presets", () => {
  const svg = motionVNode({
    as: "svg",
    viewBox: "0 0 24 24",
    role: "img",
    "aria-label": "Icon",
    class: "icon",
    d: "M0 0",
    initial: { opacity: 0 },
  });
  assertEquals(svg.tag, "svg");
  assertEquals(svg.props.viewBox, "0 0 24 24");
  assertEquals(svg.props.role, "img");
  assertEquals(svg.props["aria-label"], "Icon");
  assertEquals(svg.props.class, "icon");
  assertEquals(svg.props.d, "M0 0");
  assertEquals(svg.props.style, undefined);
  assertEquals(svg.props["data-insular-motion-style"], "9e40c58ddc60b42c");

  const path = motionVNode({
    as: "path",
    d: "M0 0 L10 0",
    stroke: "black",
    class: "line",
    initial: { opacity: 0 },
    pathDraw: { from: 0.25, to: 0.75 },
  });
  assertEquals(path.tag, "path");
  assertEquals(path.props.d, "M0 0 L10 0");
  assertEquals(path.props.stroke, "black");
  assertEquals(
    path.props["data-insular-motion"],
    '{"initial":{"opacity":0},"pathDraw":{"from":0.25,"to":0.75}}',
  );
  assertEquals(path.props["data-insular-motion-style"], "a2519a46dcb71220");
  assertEquals(path.props.style, undefined);
  assertEquals(path.props["data-insular-motion-draw"], true);
  assertEquals(path.props.pathLength, "1");
  assertEquals(path.props["stroke-dasharray"], "1");
  assertEquals(path.props["stroke-dashoffset"], "0.75");
  assertEquals(Object.keys(path.props), [
    "data-insular-motion",
    "data-insular-motion-style",
    "d",
    "stroke",
    "class",
    "data-insular-motion-draw",
    "pathLength",
    "stroke-dasharray",
    "stroke-dashoffset",
  ]);

  const inlinePath = motionVNode(
    {
      as: "path",
      d: "M0 0 L10 0",
      initial: { opacity: 0 },
      pathDraw: { from: 0.25, to: 0.75 },
    },
    [],
    "inline",
  );
  assertEquals(
    inlinePath.props.style,
    "opacity:0;--insular-motion-dash-to:0.25",
  );
  assertEquals(inlinePath.props["data-insular-motion-style"], undefined);

  const follow = motionVNode({
    as: "svg",
    viewBox: "0 0 100 100",
    pathFollow: { path: "M0 0 L100 0", from: 0.5 },
    style: "color: red",
  });
  assertEquals(follow.props.style, "color: red");
  assertEquals(follow.props["data-insular-motion-style"], "9e640aded203be1c");
  assertEquals(follow.props.viewBox, "0 0 100 100");
  assertEquals(follow.props["data-insular-motion-follow"], true);

  const inlineFollow = motionVNode(
    {
      as: "svg",
      pathFollow: { path: "M0 0 L100 0", from: 0.5 },
      style: "color: red",
    },
    [],
    "inline",
  );
  assertEquals(
    inlineFollow.props.style,
    "offset-path:path('M0 0 L100 0');offset-distance:50%;--insular-motion-path-to:100%; color: red",
  );
  assertEquals(inlineFollow.props["data-insular-motion-style"], undefined);

  const div = motionVNode({
    as: "div",
    d: "M0 0",
    pathDraw: { from: 0 },
    pathFollow: { path: "M0 0" },
  });
  assertEquals(div.props.d, undefined);
  assertEquals(div.props["data-insular-motion-draw"], undefined);
  assertEquals(div.props["data-insular-motion-style"], "bd39720b2962cd78");
  assertEquals(div.props.style, undefined);
  assertEquals(div.props["data-insular-motion-follow"], true);

  const variant = motionVNode({
    as: "path",
    variants: {
      go: { from: 0.5, to: 1 },
    },
    pathDraw: "go",
  });
  assertEquals(variant.props["stroke-dashoffset"], "0.5");
  assertEquals(variant.props["--insular-motion-dash-to"], undefined);
  assertEquals(variant.props.style, undefined);
  assertEquals(variant.props["data-insular-motion-style"], "64c5bfb55fc42d79");

  const invalid = motionVNode({
    as: "path",
    pathDraw: { from: 2 },
    pathFollow: { path: "not a path" },
  });
  assertEquals(invalid.props["data-insular-motion-draw"], undefined);
  assertEquals(invalid.props["data-insular-motion-follow"], undefined);
  assertEquals(invalid.props.style, undefined);
  assertEquals(invalid.props["data-insular-motion-style"], undefined);

  const invalidFollow = motionVNode({
    as: "div",
    pathFollow: { path: 3 },
  });
  assertEquals(invalidFollow.props.style, undefined);
  assertEquals(invalidFollow.props["data-insular-motion-style"], undefined);

  const invalidRange = motionVNode({
    as: "div",
    pathFollow: { path: "M0 0", to: 1.5 },
  });
  assertEquals(invalidRange.props.style, undefined);
  assertEquals(invalidRange.props["data-insular-motion-style"], undefined);

  const morph = motionVNode({ pathMorph: { opacity: 0 } });
  assertEquals(
    morph.props["data-insular-motion"],
    '{"pathMorph":{"opacity":0}}',
  );
});

test("isSvgTag and path validation cover svg and path matrices", () => {
  assertEquals(isSvgTag("svg"), true);
  assertEquals(isSvgTag("path"), true);
  assertEquals(isSvgTag("clipPath"), true);
  assertEquals(isSvgTag("div"), false);

  for (const [path, expected] of [
    ["M0 0 L10 10", true],
    ["  m 1,2 c 3 4 5 6 7 8 z ", true],
    ["M0.5 -1e2 A 2 2 0 0 1 4 4", true],
    ["", false],
    ["L0 0", false],
    ["M", false],
    ["M0 0 ' ; drop", false],
    ["M0 0L1 1", false],
  ] as const) {
    assertEquals(isValidSvgPathData(path), expected, path);
  }
});

test("finishMotionPath applies final draw and follow state and validates configs", () => {
  const doc = new MockDocument();
  const path = styled(doc.createElement("path"));
  finishMotionPath(asElement(path), {
    pathDraw: { from: 0.25, to: 0.75 },
  });
  assertEquals(path.getAttribute("pathLength"), "1");
  assertEquals(path.getAttribute("stroke-dasharray"), "1");
  assertEquals(path.getAttribute("stroke-dashoffset"), "0.25");

  const follow = styled(doc.createElement("div"));
  finishMotionPath(asElement(follow), {
    pathFollow: { path: "M0 0 L10 0", from: 0.5, to: 1 },
  });
  assertEquals(follow.style?.offsetPath, "path('M0 0 L10 0')");
  assertEquals(follow.style?.offsetDistance, "100%");

  const plain = doc.createElement("div");
  plain.setAttribute("style", "color: red; offset-distance: 5%");
  finishMotionPath(asElement(plain), {
    pathFollow: { path: "M0 0", from: 0, to: 1 },
  });
  assertEquals(
    plain.getAttribute("style"),
    "color: red;offset-path:path('M0 0');--insular-motion-path-to:100%;offset-distance:100%",
  );

  const wrongShape = doc.createElement("div");
  finishMotionPath(asElement(wrongShape), {
    pathDraw: { from: 0, to: 1 },
  });
  assertEquals(wrongShape.getAttribute("pathLength"), null);

  const invalid = doc.createElement("div");
  finishMotionPath(asElement(invalid), {
    pathDraw: { from: 2 },
    pathFollow: { path: "bad" },
  });
  assertEquals(invalid.getAttribute("style"), null);

  const defaults = styled(doc.createElement("path"));
  finishMotionPath(asElement(defaults), { pathDraw: {} });
  assertEquals(defaults.getAttribute("stroke-dashoffset"), "0");

  const followDefaults = styled(doc.createElement("div"));
  finishMotionPath(asElement(followDefaults), {
    pathFollow: { path: "M0 0" },
  });
  assertEquals(followDefaults.style?.offsetDistance, "100%");
});

test("mountMotionPath animates tween channels and finishes at targets", () => {
  const doc = new MockDocument();
  setView(doc, false);
  const path = styled(doc.createElement("path"));
  doc.body.appendChild(path);
  const circle = styled(doc.createElement("circle"));
  doc.body.appendChild(circle);
  vi.useFakeTimers();
  try {
    let done = 0;
    const started = mountMotionPath(
      asElement(path),
      { pathDraw: { from: 0, to: 1 } },
      transitionFor({
        transition: { duration: 0.032, delay: 0.01, easing: "linear" },
      }),
      () => {
        done += 1;
      },
    );
    assertEquals(started, true);
    assertEquals(path.getAttribute("stroke-dashoffset"), "1");
    vi.advanceTimersByTime(10);
    vi.advanceTimersByTime(16);
    assertEquals(path.getAttribute("stroke-dashoffset") !== "1", true);
    vi.advanceTimersByTime(100);
    assertEquals(done, 1);
    assertEquals(path.getAttribute("stroke-dashoffset"), "0");

    let followDone = 0;
    const followStarted = mountMotionPath(
      asElement(circle),
      { pathFollow: { path: "M0 0 L10 0", from: 0, to: 1 } },
      transitionFor({ transition: { duration: 0.032, easing: "linear" } }),
      () => {
        followDone += 1;
      },
    );
    assertEquals(followStarted, true);
    assertEquals(circle.style?.offsetPath, "path('M0 0 L10 0')");
    vi.advanceTimersByTime(16);
    assertEquals(circle.style?.offsetDistance !== "0%", true);
    vi.advanceTimersByTime(100);
    assertEquals(followDone, 1);
    assertEquals(circle.style?.offsetDistance, "100%");

    let immediateDone = 0;
    const immediate = styled(doc.createElement("path"));
    const immediateStarted = mountMotionPath(
      asElement(immediate),
      { pathDraw: { from: 0, to: 1 } },
      transitionFor({ transition: { duration: 0 } }),
      () => {
        immediateDone += 1;
      },
    );
    assertEquals(immediateStarted, false);
    assertEquals(immediateDone, 0);
    assertEquals(immediate.getAttribute("stroke-dashoffset"), "0");

    let equalDone = 0;
    const equal = styled(doc.createElement("path"));
    assertEquals(
      mountMotionPath(
        asElement(equal),
        { pathDraw: { from: 0.5, to: 0.5 } },
        transitionFor({ transition: { duration: 0.1 } }),
        () => {
          equalDone += 1;
        },
      ),
      false,
    );
    assertEquals(equalDone, 0);
    assertEquals(equal.getAttribute("stroke-dashoffset"), "0.5");

    let delayedDone = 0;
    const delayed = styled(doc.createElement("path"));
    assertEquals(
      mountMotionPath(
        asElement(delayed),
        { pathDraw: { from: 0, to: 1 } },
        transitionFor({ transition: { duration: 0, delay: 0.01 } }),
        () => {
          delayedDone += 1;
        },
      ),
      true,
    );
    vi.advanceTimersByTime(10);
    assertEquals(delayedDone, 1);
    assertEquals(delayed.getAttribute("stroke-dashoffset"), "0");

    const none = styled(doc.createElement("div"));
    assertEquals(
      mountMotionPath(
        asElement(none),
        { pathDraw: { from: 0 } },
        transitionFor({}),
        () => {},
      ),
      false,
    );
    assertEquals(
      mountMotionPath(asElement(none), {}, transitionFor({}), () => {}),
      false,
    );
  } finally {
    vi.useRealTimers();
  }
});

test("mountMotionPath spring, cancellation and unmount stop work", () => {
  const doc = new MockDocument();
  setView(doc, false);
  const path = styled(doc.createElement("path"));
  doc.body.appendChild(path);
  vi.useFakeTimers();
  try {
    let springDone = 0;
    assertEquals(
      mountMotionPath(
        asElement(path),
        { pathDraw: { from: 0, to: 1 } },
        transitionFor({
          transition: { type: "spring", stiffness: 150, damping: 15 },
        }),
        () => {
          springDone += 1;
        },
      ),
      true,
    );
    vi.advanceTimersByTime(2000);
    assertEquals(springDone, 1);
    assertEquals(path.getAttribute("stroke-dashoffset"), "0");

    let delayedSpringDone = 0;
    const delayedSpring = styled(doc.createElement("path"));
    assertEquals(
      mountMotionPath(
        asElement(delayedSpring),
        { pathDraw: { from: 0, to: 1 } },
        transitionFor({ transition: { type: "spring", delay: 0.01 } }),
        () => {
          delayedSpringDone += 1;
        },
      ),
      true,
    );
    vi.advanceTimersByTime(5);
    stopMotionPath(asElement(delayedSpring));
    vi.advanceTimersByTime(2000);
    assertEquals(delayedSpringDone, 0);

    let lateSpringDone = 0;
    const lateSpring = styled(doc.createElement("path"));
    mountMotionPath(
      asElement(lateSpring),
      { pathDraw: { from: 0, to: 1 } },
      transitionFor({ transition: { type: "spring", delay: 0.01 } }),
      () => {
        lateSpringDone += 1;
      },
    );
    vi.advanceTimersByTime(2000);
    assertEquals(lateSpringDone, 1);

    let cappedDone = 0;
    const capped = styled(doc.createElement("path"));
    mountMotionPath(
      asElement(capped),
      { pathDraw: { from: 0, to: 1 } },
      {
        ...transitionFor({ transition: { type: "spring" } }),
        stiffness: 0,
        damping: 0,
        mass: 1,
      },
      () => {
        cappedDone += 1;
      },
    );
    vi.advanceTimersByTime(1000);
    assertEquals(cappedDone, 0);
    vi.advanceTimersByTime(20000);
    assertEquals(cappedDone, 1);

    let tweenDone = 0;
    const cancelled = styled(doc.createElement("path"));
    mountMotionPath(
      asElement(cancelled),
      { pathDraw: { from: 0, to: 1 } },
      transitionFor({ transition: { duration: 0.1 } }),
      () => {
        tweenDone += 1;
      },
    );
    vi.advanceTimersByTime(16);
    stopMotionPath(asElement(cancelled));
    stopMotionPath(asElement(cancelled));
    vi.advanceTimersByTime(200);
    assertEquals(tweenDone, 0);

    let delayedTweenDone = 0;
    const delayedTween = styled(doc.createElement("path"));
    mountMotionPath(
      asElement(delayedTween),
      { pathDraw: { from: 0, to: 1 } },
      transitionFor({ transition: { duration: 0.1, delay: 0.01 } }),
      () => {
        delayedTweenDone += 1;
      },
    );
    vi.advanceTimersByTime(5);
    stopMotionPath(asElement(delayedTween));
    vi.advanceTimersByTime(200);
    assertEquals(delayedTweenDone, 0);
  } finally {
    vi.useRealTimers();
  }
});

test("mountMotion integrates path presets, reduced motion and unmount", () => {
  const doc = new MockDocument();
  setView(doc, false);
  const path = styled(doc.createElement("path"));
  for (const [name, value] of Object.entries({
    "data-insular-motion": configAttr({
      pathDraw: { from: 0, to: 1 },
      pathFollow: { path: "M0 0 L10 0", from: 0, to: 1 },
      transition: { duration: 0.032 },
    }),
  })) {
    path.setAttribute(name, value);
  }
  doc.body.appendChild(path);
  vi.useFakeTimers();
  try {
    mountMotion(asDoc(doc));
    assertEquals(path.getAttribute("data-insular-motion-ready"), null);
    vi.advanceTimersByTime(100);
    assertEquals(path.getAttribute("data-insular-motion-ready"), "");
    assertEquals(path.getAttribute("stroke-dashoffset"), "0");
    assertEquals(path.style?.offsetDistance, "100%");

    const reducedDoc = new MockDocument();
    setView(reducedDoc, true);
    const reduced = styled(reducedDoc.createElement("path"));
    reduced.setAttribute(
      "data-insular-motion",
      configAttr({
        pathDraw: { from: 0, to: 1 },
        pathFollow: { path: "M0 0 L10 0", from: 0, to: 1 },
        transition: { duration: 1 },
      }),
    );
    reducedDoc.body.appendChild(reduced);
    mountMotion(asDoc(reducedDoc));
    assertEquals(reduced.getAttribute("data-insular-motion-ready"), "");
    assertEquals(reduced.getAttribute("stroke-dashoffset"), "0");
    assertEquals(reduced.style?.offsetDistance, "100%");

    const stopped = styled(doc.createElement("path"));
    stopped.setAttribute(
      "data-insular-motion",
      configAttr({
        pathDraw: { from: 0, to: 1 },
        transition: { duration: 1 },
      }),
    );
    doc.body.appendChild(stopped);
    mountMotion(asDoc(doc));
    unmountMotion(asElement(stopped));
    vi.advanceTimersByTime(2000);
    assertEquals(stopped.getAttribute("stroke-dashoffset"), "1");
  } finally {
    vi.useRealTimers();
  }
});

test("diffpatch creates SVG elements in the SVG namespace", () => {
  const doc = new MockDocument();
  const svg = create(
    h("svg", { viewBox: "0 0 10 10" }, h("path", { d: "M0 0 L10 10" })),
    asDoc(doc),
  ) as unknown as MockElement;
  assertEquals(svg.namespaceURI, "http://www.w3.org/2000/svg");
  const path = svg.childNodes[0] as unknown as MockElement;
  assertEquals(path.namespaceURI, "http://www.w3.org/2000/svg");

  const motionPath = create(
    motionVNode({ as: "path", d: "M0 0", pathDraw: { from: 0 } }),
    asDoc(doc),
  ) as unknown as MockElement;
  assertEquals(motionPath.namespaceURI, "http://www.w3.org/2000/svg");
  assertEquals(motionPath.getAttribute("data-insular-motion-draw"), "");
  assertEquals(motionPath.getAttribute("stroke-dashoffset"), "1");
});
