/**
 * Tests for the island runtime.
 *
 * @module
 */

import { vi } from "vitest";
import { AssertionError, assert, assertEquals, assertSame } from "./assert.ts";
import { create } from "../src/diffpatch.ts";
import { seedIslandState } from "../src/component.ts";
import { fragment, h } from "../src/vdom.ts";
import type { VNode } from "../src/vdom.ts";
import {
  animationFrame,
  batch,
  collectIslandRanges,
  createIsland,
  createIslandRange,
  createRangeRoot,
  emit,
  focus,
  interval,
  type IslandEvent,
  type IslandModule,
  type Listen,
  mountAll,
  mountNew,
  none,
  on,
  parseIslandProps,
  task,
} from "../src/island.ts";
import {
  MockComment,
  MockDocument,
  MockElement,
  MockEvent,
} from "./dom-mock.ts";

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asElement(el: MockElement): Element {
  return el as unknown as Element;
}

function asParent(doc: MockDocument): ParentNode {
  return doc as unknown as ParentNode;
}

function required<T>(value: T | null, message = "expected non-null"): T {
  if (value === null) {
    throw new AssertionError(message);
  }

  return value;
}

function findElement(root: MockElement, selector: string): MockElement | null {
  for (const child of root.children) {
    if (child.matches(selector)) {
      return child;
    }

    const nested = findElement(child, selector);

    if (nested !== null) {
      return nested;
    }
  }

  return null;
}

function requireOnListener(
  listen: Listen<unknown>,
): Extract<Listen<unknown>, { tag: "on" }> {
  if (listen.tag !== "on") {
    throw new AssertionError("expected on listener");
  }

  return listen;
}

async function captureAsyncErrors(
  run: () => void | Promise<void>,
): Promise<string[]> {
  const errors: string[] = [];
  const original = console.error;

  console.error = (...args: unknown[]) => {
    errors.push(args.map(String).join(" "));
  };

  try {
    await run();
  } finally {
    console.error = original;
  }

  return errors;
}

interface EventConstructorCase {
  readonly name: string;
  readonly event: unknown;
  readonly expected: unknown;
}

test.each<EventConstructorCase>([
  {
    name: "none returns a none event",
    event: none(),
    expected: { tag: "none" },
  },
  {
    name: "batch preserves an empty event list",
    event: batch([]),
    expected: { tag: "batch", events: [] },
  },
  {
    name: "batch preserves event order",
    event: batch([none(), emit("ping", 1), focus("#a")]),
    expected: {
      tag: "batch",
      events: [
        { tag: "none" },
        { tag: "emit", name: "ping", detail: 1 },
        { tag: "focus", selector: "#a" },
      ],
    },
  },
  {
    name: "batch nests batches",
    event: batch([batch([none()])]),
    expected: {
      tag: "batch",
      events: [{ tag: "batch", events: [{ tag: "none" }] }],
    },
  },
  {
    name: "emit preserves name and detail",
    event: emit("ping", { value: 42 }),
    expected: { tag: "emit", name: "ping", detail: { value: 42 } },
  },
  {
    name: "emit preserves null detail",
    event: emit("ping", null),
    expected: { tag: "emit", name: "ping", detail: null },
  },
  {
    name: "emit preserves an empty name",
    event: emit("", "detail"),
    expected: { tag: "emit", name: "", detail: "detail" },
  },
  {
    name: "focus preserves the selector",
    event: focus("#target"),
    expected: { tag: "focus", selector: "#target" },
  },
  {
    name: "interval preserves delay and message",
    event: interval(20, "tick"),
    expected: { tag: "interval", ms: 20, msg: "tick" },
  },
  {
    name: "interval accepts zero delay and null message",
    event: interval(0, null),
    expected: { tag: "interval", ms: 0, msg: null },
  },
  {
    name: "animationFrame preserves the message",
    event: animationFrame({ type: "frame" }),
    expected: { tag: "animation-frame", msg: { type: "frame" } },
  },
  {
    name: "animationFrame accepts a null message",
    event: animationFrame(null),
    expected: { tag: "animation-frame", msg: null },
  },
])("$name", ({ event, expected }) => {
  assertEquals(event, expected);
});

interface TaskConstructorCase {
  readonly name: string;
  readonly run: (send: (msg: string) => void) => Promise<void>;
}

test.each<TaskConstructorCase>([
  {
    name: "task preserves an empty run function",
    run: async () => {},
  },
  {
    name: "task preserves a sending run function",
    run: async (send) => {
      send("x");
    },
  },
])("$name", ({ run }) => {
  const event = task(run);

  if (event.tag !== "task") {
    throw new AssertionError("expected task event");
  }

  assertSame(event.run, run);
});

const msgA = () => "a";
const msgB = () => "b";

interface OnOverloadCase {
  readonly name: string;
  readonly build: () => Listen<unknown>;
  readonly expectedEvent: string;
  readonly hasSelector: boolean;
  readonly expectedSelector?: string;
  readonly expectedMsg: (event: Event) => unknown;
}

test.each<OnOverloadCase>([
  {
    name: "on two-argument overload omits selector",
    build: () => on("click", msgA),
    expectedEvent: "click",
    hasSelector: false,
    expectedMsg: msgA,
  },
  {
    name: "on selector overload includes selector",
    build: () => on("click", ".item", msgB),
    expectedEvent: "click",
    hasSelector: true,
    expectedSelector: ".item",
    expectedMsg: msgB,
  },
  {
    name: "on selector overload preserves an empty selector",
    build: () => on("click", "", msgB),
    expectedEvent: "click",
    hasSelector: true,
    expectedSelector: "",
    expectedMsg: msgB,
  },
])(
  "$name",
  ({ build, expectedEvent, hasSelector, expectedSelector, expectedMsg }) => {
    const result = requireOnListener(build());

    assertEquals(result.event, expectedEvent);
    assertEquals("selector" in result, hasSelector);

    if (hasSelector) {
      assertEquals(result.selector, expectedSelector);
    }

    assertSame(result.msg, expectedMsg);
  },
);

interface OnErrorCase {
  readonly name: string;
  readonly call: () => unknown;
}

test.each<OnErrorCase>([
  {
    name: "on selector without message function throws TypeError",
    call: () =>
      (on as unknown as (event: string, selector: string) => unknown)(
        "click",
        ".item",
      ),
  },
  {
    name: "on selector with null message throws TypeError",
    call: () =>
      (
        on as unknown as (
          event: string,
          selector: string,
          msg: unknown,
        ) => unknown
      )("click", ".item", null),
  },
  {
    name: "on selector with string message throws TypeError",
    call: () =>
      (
        on as unknown as (
          event: string,
          selector: string,
          msg: unknown,
        ) => unknown
      )("click", ".item", "not a function"),
  },
  {
    name: "on selector with undefined message throws TypeError",
    call: () =>
      (
        on as unknown as (
          event: string,
          selector: string,
          msg: unknown,
        ) => unknown
      )("click", ".item", undefined),
  },
  {
    name: "on selector with number message throws TypeError",
    call: () =>
      (
        on as unknown as (
          event: string,
          selector: string,
          msg: unknown,
        ) => unknown
      )("click", ".item", 42),
  },
  {
    name: "on undefined selector or message throws TypeError",
    call: () =>
      (on as unknown as (event: string, selectorOrMsg: unknown) => unknown)(
        "click",
        undefined,
      ),
  },
])("$name", ({ call }) => {
  let caught: unknown = null;

  try {
    call();
  } catch (error) {
    caught = error;
  }

  assert(
    caught instanceof TypeError,
    `expected TypeError, got ${String(caught)}`,
  );
  assert(
    (caught as Error).message.includes("msg function"),
    `unexpected message: ${(caught as Error).message}`,
  );
});

interface MountCase {
  readonly name: string;
  readonly prefill?: Exclude<VNode, null>;
  readonly view: VNode;
  readonly expectedText: string;
  readonly expectedChildCount: number;
}

test.each<MountCase>([
  {
    name: "mounts the initial view into an empty root",
    view: h("p", {}, "hello island"),
    expectedText: "hello island",
    expectedChildCount: 1,
  },
  {
    name: "replaces an existing child with the rendered view",
    prefill: h("p", {}, "old"),
    view: h("p", {}, "new"),
    expectedText: "new",
    expectedChildCount: 1,
  },
  {
    name: "replaces an existing child with a different tag",
    prefill: h("span", {}, "old"),
    view: h("p", {}, "new"),
    expectedText: "new",
    expectedChildCount: 1,
  },
  {
    name: "leaves an empty root empty for a null view",
    view: null,
    expectedText: "",
    expectedChildCount: 0,
  },
  {
    name: "removes an existing child for a null view",
    prefill: h("p", {}, "old"),
    view: null,
    expectedText: "",
    expectedChildCount: 0,
  },
])("$name", (testCase) => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  if (testCase.prefill !== undefined) {
    const prefilled = required(
      create(testCase.prefill, asDoc(doc)),
      "prefill node",
    );

    root.appendChild(prefilled as unknown as MockElement);
  }

  const module: IslandModule<
    Record<string, never>,
    Record<string, never>,
    never
  > = {
    init: () => [{}, none()],
    update: (_msg, model) => [model, none()],
    view: () => testCase.view,
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  assertEquals(root.childNodes.length, testCase.expectedChildCount);
  assertEquals(root.textContent, testCase.expectedText);
});

test("createIsland passes props to init and root to update context", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  const props = { label: "hi" };
  const seen: unknown[] = [];

  const module: IslandModule<
    { label: string },
    { label: string },
    { type: "inc" }
  > = {
    init: (initialProps, initRoot) => {
      seen.push(initialProps, initRoot);
      return [initialProps, none()];
    },
    update: (_msg, model, ctx) => {
      seen.push(ctx.root);
      return [{ label: `${model.label}!` }, none()];
    },
    view: (model, send) =>
      h("button", { onclick: () => send({ type: "inc" }) }, model.label),
  };

  createIsland(module, asElement(root), props, asDoc(doc));
  assertEquals(root.textContent, "hi");
  assertSame(seen[0], props);
  assertSame(seen[1], root);

  const button = required(findElement(root, "button"), "button");

  button.dispatchEvent(new Event("click"));
  assertEquals(root.textContent, "hi!");
  assertSame(seen[2], root);
});

test("createIsland seeds TSX state from server props and preserves markup", () => {
  type PanelState = { count: number };
  const component = {
    state: {
      initial: { count: 0 },
      variants: [{ count: 0 }, { count: 2 }],
    },
    transitions: {
      increment: ({ state }: { state: PanelState }): PanelState => ({
        count: state.count + 1,
      }),
    },
    render: ({
      props,
      state,
    }: {
      props: Record<string, unknown>;
      state: PanelState;
    }) =>
      h("section", { class: "panel" }, [
        h("p", {}, String(props.label ?? "")),
        h("button", {}, String(state.count)),
      ]),
  };
  const doc = new MockDocument();
  const root = doc.createElement("div");

  root.setAttribute("data-insular-component", "panel");
  root.setAttribute("data-insular-island", "panel");
  doc.body.appendChild(root);
  const serverState: PanelState = { count: 2 };
  const serverNode = create(
    component.render({ props: { label: "Hi" }, state: serverState }),
    asDoc(doc),
  ) as unknown as MockElement | null;

  if (serverNode) {
    root.appendChild(serverNode);
  }

  const beforeMarkup = root.innerHTML;
  const module: IslandModule<
    Record<string, unknown>,
    { props: Record<string, unknown>; state: PanelState },
    string
  > = {
    init: (props) => {
      const seeded = seedIslandState<Record<string, unknown>, PanelState>(
        component,
        props,
      );

      return [{ props: seeded.props, state: seeded.state }, none()];
    },
    update: (_msg, model) => [
      {
        ...model,
        state: component.transitions.increment({ state: model.state }),
      },
      none(),
    ],
    view: (model) =>
      component.render({ props: model.props, state: model.state }),
    listen: () => [{ tag: "on", event: "click", msg: () => "increment" }],
  };

  createIsland(
    module,
    asElement(root),
    { label: "Hi", state: serverState },
    asDoc(doc),
  );

  assertEquals(root.innerHTML, beforeMarkup);
  const button = required(findElement(root, "button"), "button");

  button.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(root.textContent, "Hi3");
});

interface InitEventCase {
  readonly name: string;
  readonly event: IslandEvent<never>;
  readonly expectedEvents: Array<{
    readonly name: string;
    readonly detail: unknown;
  }>;
}

test.each<InitEventCase>([
  {
    name: "init none event does nothing",
    event: none<never>(),
    expectedEvents: [],
  },
  {
    name: "init emit event dispatches a custom event",
    event: emit<never>("ping", { value: 42 }),
    expectedEvents: [{ name: "ping", detail: { value: 42 } }],
  },
  {
    name: "init batch event runs in order",
    event: batch<never>([emit("a", 1), emit("b", 2)]),
    expectedEvents: [
      { name: "a", detail: 1 },
      { name: "b", detail: 2 },
    ],
  },
  {
    name: "init nested batch event runs in order",
    event: batch<never>([batch([emit("a", 1)]), emit("b", 2)]),
    expectedEvents: [
      { name: "a", detail: 1 },
      { name: "b", detail: 2 },
    ],
  },
])("$name", ({ event, expectedEvents }) => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  const captured: Array<{ name: string; detail: unknown }> = [];

  for (const expected of expectedEvents) {
    root.addEventListener(expected.name, (domEvent) => {
      captured.push({
        name: expected.name,
        detail: (domEvent as CustomEvent).detail,
      });
    });
  }

  const module: IslandModule<
    Record<string, never>,
    Record<string, never>,
    never
  > = {
    init: () => [{}, event],
    update: (_msg, model) => [model, none()],
    view: () => h("p", {}, "init"),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  assertEquals(root.textContent, "init");
  assertEquals(captured, expectedEvents);
});

interface UpdateEventCase {
  readonly name: string;
  readonly event: IslandEvent<{ type: "inc" }>;
  readonly expectedText: string;
  readonly expectedEvents: Array<{
    readonly name: string;
    readonly detail: unknown;
  }>;
}

test.each<UpdateEventCase>([
  {
    name: "update none event re-renders the model",
    event: none<{ type: "inc" }>(),
    expectedText: "1",
    expectedEvents: [],
  },
  {
    name: "update emit event dispatches a custom event",
    event: emit<{ type: "inc" }>("ping", { value: 42 }),
    expectedText: "1",
    expectedEvents: [{ name: "ping", detail: { value: 42 } }],
  },
  {
    name: "update batch event runs in order",
    event: batch<{ type: "inc" }>([emit("a", 1), emit("b", 2)]),
    expectedText: "1",
    expectedEvents: [
      { name: "a", detail: 1 },
      { name: "b", detail: 2 },
    ],
  },
  {
    name: "update nested batch event runs in order",
    event: batch<{ type: "inc" }>([batch([emit("a", 1)]), emit("b", 2)]),
    expectedText: "1",
    expectedEvents: [
      { name: "a", detail: 1 },
      { name: "b", detail: 2 },
    ],
  },
])("$name", ({ event, expectedText, expectedEvents }) => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  const captured: Array<{ name: string; detail: unknown }> = [];

  for (const expected of expectedEvents) {
    root.addEventListener(expected.name, (domEvent) => {
      captured.push({
        name: expected.name,
        detail: (domEvent as CustomEvent).detail,
      });
    });
  }

  const module: IslandModule<
    Record<string, never>,
    { count: number },
    { type: "inc" }
  > = {
    init: () => [{ count: 0 }, none()],
    update: (_msg, model) => [{ count: model.count + 1 }, event],
    view: (model, send) =>
      h("div", {}, [
        h("span", {}, String(model.count)),
        h("button", { onclick: () => send({ type: "inc" }) }, "inc"),
      ]),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  const button = required(findElement(root, "button"), "button");

  button.dispatchEvent(new Event("click"));
  assertEquals(
    required(findElement(root, "span"), "span").textContent,
    expectedText,
  );
  assertEquals(captured, expectedEvents);
});

interface TaskCase {
  readonly name: string;
  readonly run: (send: (msg: "ready") => void) => Promise<void>;
  readonly expectedText: string;
  readonly expectedErrors: string[][];
}

test.each<TaskCase>([
  {
    name: "task sends a message synchronously",
    run: (send) => {
      send("ready");
      return Promise.resolve();
    },
    expectedText: "ready",
    expectedErrors: [],
  },
  {
    name: "task awaits before sending a message",
    run: async (send) => {
      await Promise.resolve();
      send("ready");
    },
    expectedText: "ready",
    expectedErrors: [],
  },
  {
    name: "task rejection is logged and does not update the model",
    run: () => Promise.reject(new Error("boom")),
    expectedText: "waiting",
    expectedErrors: [["island task failed:", "boom"]],
  },
])("$name", async ({ run, expectedText, expectedErrors }) => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  const module: IslandModule<
    Record<string, never>,
    { ready: boolean },
    "ready"
  > = {
    init: () => [{ ready: false }, task(run)],
    update: () => [{ ready: true }, none()],
    view: (model) => h("span", {}, model.ready ? "ready" : "waiting"),
  };

  const errors = await captureAsyncErrors(async () => {
    createIsland(module, asElement(root), {}, asDoc(doc));
    await new Promise((resolve) => setTimeout(resolve, 0));
  });

  assertEquals(root.textContent, expectedText);
  assertEquals(errors.length, expectedErrors.length);

  expectedErrors.forEach((fragments, index) => {
    for (const fragment of fragments) {
      assert(
        errors[index].includes(fragment),
        `expected error ${index} to include "${fragment}", got "${errors[index]}"`,
      );
    }
  });
});

interface FocusCase {
  readonly name: string;
  readonly selector: string;
  readonly htmlElementClass: "mock" | "other";
  readonly expectedFocused: boolean;
}

test.each<FocusCase>([
  {
    name: "focus event focuses a matching HTMLElement",
    selector: "#name",
    htmlElementClass: "mock",
    expectedFocused: true,
  },
  {
    name: "focus event ignores a missing selector",
    selector: "#missing",
    htmlElementClass: "mock",
    expectedFocused: false,
  },
  {
    name: "focus event ignores a target that is not an HTMLElement",
    selector: "#name",
    htmlElementClass: "other",
    expectedFocused: false,
  },
])("$name", ({ selector, htmlElementClass, expectedFocused }) => {
  const descriptor = Object.getOwnPropertyDescriptor(globalThis, "HTMLElement");
  let focused = 0;

  (globalThis as unknown as Record<string, unknown>).HTMLElement =
    htmlElementClass === "mock" ? MockElement : class Other {};

  try {
    const doc = new MockDocument();
    const root = doc.createElement("div");
    const module: IslandModule<
      Record<string, never>,
      Record<string, never>,
      { type: "focus" }
    > = {
      init: () => [{}, none()],
      update: (_msg, model) => [model, focus(selector)],
      view: () => h("input", { id: "name" }),
      listen: () => [on("click", () => ({ type: "focus" }))],
    };

    createIsland(module, asElement(root), {}, asDoc(doc));

    const input = required(findElement(root, "#name"), "input");

    Object.assign(input, {
      focus: () => {
        focused += 1;
      },
    });

    root.dispatchEvent(new Event("click", { bubbles: true }));
  } finally {
    if (descriptor === undefined) {
      delete (globalThis as unknown as Record<string, unknown>).HTMLElement;
    } else {
      Object.defineProperty(globalThis, "HTMLElement", descriptor);
    }
  }

  assertEquals(focused, expectedFocused ? 1 : 0);
});

type CountMsg = { type: "inc" };

interface OnSubscriptionCase {
  readonly name: string;
  readonly listen: () => Listen<CountMsg>[];
  readonly target: "root" | "inc" | "other";
  readonly expectedCount: number;
}

const incMsg = (): CountMsg => ({ type: "inc" });

test.each<OnSubscriptionCase>([
  {
    name: "plain listener receives an event dispatched on the root",
    listen: () => [on("click", incMsg)],
    target: "root",
    expectedCount: 1,
  },
  {
    name: "plain listener receives a bubbled event from a child",
    listen: () => [on("click", incMsg)],
    target: "inc",
    expectedCount: 1,
  },
  {
    name: "delegated selector receives a matching target",
    listen: () => [on("click", ".inc", incMsg)],
    target: "inc",
    expectedCount: 1,
  },
  {
    name: "delegated selector ignores a nonmatching target",
    listen: () => [on("click", ".inc", incMsg)],
    target: "other",
    expectedCount: 0,
  },
  {
    name: "delegated selector ignores a root target",
    listen: () => [on("click", ".inc", incMsg)],
    target: "root",
    expectedCount: 0,
  },
])("$name", ({ listen, target, expectedCount }) => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  const module: IslandModule<
    Record<string, never>,
    { count: number },
    CountMsg
  > = {
    init: () => [{ count: 0 }, none()],
    update: (_msg, model) => [{ count: model.count + 1 }, none()],
    view: (model) =>
      h("div", {}, [
        h("p", {}, String(model.count)),
        h("button", { class: "inc" }, "inc"),
        h("button", { class: "other" }, "other"),
      ]),
    listen,
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  if (target === "root") {
    root.dispatchEvent(new Event("click", { bubbles: true }));
  } else {
    const element = required(
      findElement(root, target === "inc" ? ".inc" : ".other"),
      target,
    );

    element.dispatchEvent(new Event("click", { bubbles: true }));
  }

  assertEquals(
    required(findElement(root, "p"), "count").textContent,
    String(expectedCount),
  );
});

test("listener subscriptions are refreshed without duplication", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  const module: IslandModule<
    Record<string, never>,
    { count: number },
    CountMsg
  > = {
    init: () => [{ count: 0 }, none()],
    update: (_msg, model) => [{ count: model.count + 1 }, none()],
    view: (model) => h("p", {}, String(model.count)),
    listen: () => [on("click", incMsg)],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  root.dispatchEvent(new Event("click"));
  assertEquals(root.textContent, "1");
  root.dispatchEvent(new Event("click"));
  assertEquals(root.textContent, "2");
});

test("listener subscriptions are removed when listen returns none", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  const module: IslandModule<
    Record<string, never>,
    { count: number; listening: boolean },
    CountMsg
  > = {
    init: () => [{ count: 0, listening: true }, none()],
    update: (_msg, model) => [
      { count: model.count + 1, listening: false },
      none(),
    ],
    view: (model) => h("p", {}, String(model.count)),
    listen: (model) => (model.listening ? [on("click", incMsg)] : []),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  root.dispatchEvent(new Event("click"));
  assertEquals(root.textContent, "1");
  root.dispatchEvent(new Event("click"));
  assertEquals(root.textContent, "1");
});

interface IntervalCase {
  readonly name: string;
  readonly limit: number;
  readonly steps: Array<{
    readonly advance: number;
    readonly expected: number;
  }>;
}

test.each<IntervalCase>([
  {
    name: "interval subscription fires on each tick",
    limit: 5,
    steps: [
      { advance: 100, expected: 1 },
      { advance: 100, expected: 2 },
      { advance: 100, expected: 3 },
    ],
  },
  {
    name: "interval subscription is cleared when listen returns none",
    limit: 2,
    steps: [
      { advance: 100, expected: 1 },
      { advance: 100, expected: 2 },
      { advance: 300, expected: 2 },
    ],
  },
])("$name", ({ limit, steps }) => {
  vi.useFakeTimers();

  try {
    const doc = new MockDocument();
    const root = doc.createElement("div");
    const module: IslandModule<
      Record<string, never>,
      { count: number },
      CountMsg
    > = {
      init: () => [{ count: 0 }, none()],
      update: (_msg, model) => [{ count: model.count + 1 }, none()],
      view: (model) => h("p", {}, String(model.count)),
      listen: (model) =>
        model.count < limit ? [interval(100, { type: "inc" })] : [],
    };

    createIsland(module, asElement(root), {}, asDoc(doc));

    for (const step of steps) {
      vi.advanceTimersByTime(step.advance);
      assertEquals(root.textContent, String(step.expected));
    }
  } finally {
    vi.useRealTimers();
  }
});

interface AnimationFrameCase {
  readonly name: string;
  readonly limit: number;
}

test.each<AnimationFrameCase>([
  {
    name: "animationFrame sends until unsubscribed at one frame",
    limit: 1,
  },
  {
    name: "animationFrame sends until unsubscribed at two frames",
    limit: 2,
  },
])("$name", ({ limit }) => {
  const descriptor = Object.getOwnPropertyDescriptor(
    globalThis,
    "requestAnimationFrame",
  );
  const frames: FrameRequestCallback[] = [];

  (globalThis as unknown as Record<string, unknown>).requestAnimationFrame = (
    callback: FrameRequestCallback,
  ) => {
    frames.push(callback);
    return frames.length;
  };

  try {
    const doc = new MockDocument();
    const root = doc.createElement("div");
    const module: IslandModule<
      Record<string, never>,
      { count: number },
      CountMsg
    > = {
      init: () => [{ count: 0 }, none()],
      update: (_msg, model) => [{ count: model.count + 1 }, none()],
      view: (model) => h("p", {}, String(model.count)),
      listen: (model) =>
        model.count < limit ? [animationFrame({ type: "inc" })] : [],
    };

    createIsland(module, asElement(root), {}, asDoc(doc));

    for (let i = 0; i < limit; i += 1) {
      assert(frames.length > 0, "expected a scheduled animation frame");
      frames.shift()?.(i * 16);
    }

    let guard = 0;

    while (frames.length > 0 && guard < 10) {
      frames.shift()?.(0);
      guard += 1;
    }

    assertEquals(root.textContent, String(limit));
    assertEquals(frames.length, 0);
  } finally {
    if (descriptor === undefined) {
      delete (globalThis as unknown as Record<string, unknown>)
        .requestAnimationFrame;
    } else {
      Object.defineProperty(globalThis, "requestAnimationFrame", descriptor);
    }
  }
});

test("multiple islands mount independently", () => {
  const doc = new MockDocument();
  const rootA = doc.createElement("div");
  const rootB = doc.createElement("div");

  interface Props {}
  interface Model {
    value: string;
  }
  type Msg = never;

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{ value: "A" }, none()],
    update: (_msg, model) => [model, none()],
    view: (model) => h("span", {}, model.value),
  };

  createIsland(module, asElement(rootA), {}, asDoc(doc));

  const moduleB: IslandModule<Props, Model, Msg> = {
    init: () => [{ value: "B" }, none()],
    update: (_msg, model) => [model, none()],
    view: (model) => h("span", {}, model.value),
  };

  createIsland(moduleB, asElement(rootB), {}, asDoc(doc));

  assertEquals(rootA.textContent, "A");
  assertEquals(rootB.textContent, "B");
});

test("createIsland dispatches insular:render after initial render and re-render", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  const calls: Element[] = [];

  root.addEventListener("insular:render", (event) => {
    calls.push(event.target as Element);
  });

  interface Props {}
  interface Model {
    count: number;
  }
  type Msg = { type: "inc" };

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{ count: 0 }, none()],
    update: (_msg, model) => [{ count: model.count + 1 }, none()],
    view: (model, send) =>
      h(
        "button",
        { onclick: () => send({ type: "inc" }) },
        String(model.count),
      ),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  assertEquals(calls.length, 1);
  assertEquals(calls[0].tagName, "DIV");

  const button = required(findElement(root, "button"), "button");

  button.dispatchEvent(new Event("click"));
  assertEquals(calls.length, 2);
  assertEquals(calls[1].tagName, "DIV");
});

interface AcceptedPropsCase {
  readonly name: string;
  readonly raw: string | null;
  readonly expected: Record<string, unknown>;
}

test.each<AcceptedPropsCase>([
  {
    name: "parseIslandProps accepts absent props as an empty object",
    raw: null,
    expected: {},
  },
  {
    name: "parseIslandProps accepts empty props as an empty object",
    raw: "",
    expected: {},
  },
  {
    name: "parseIslandProps accepts an empty object",
    raw: "{}",
    expected: {},
  },
  {
    name: "parseIslandProps accepts an object with surrounding whitespace",
    raw: ' { "label": "click" } ',
    expected: { label: "click" },
  },
  {
    name: "parseIslandProps accepts an object with a label",
    raw: '{"label":"click"}',
    expected: { label: "click" },
  },
  {
    name: "parseIslandProps accepts nested values",
    raw: '{"count":2,"items":[1,null],"nested":{"ok":true}}',
    expected: { count: 2, items: [1, null], nested: { ok: true } },
  },
  {
    name: "parseIslandProps accepts null values",
    raw: '{"label":null}',
    expected: { label: null },
  },
  {
    name: "parseIslandProps keeps the last duplicate key",
    raw: '{"a":1,"a":2}',
    expected: { a: 2 },
  },
  {
    name: "parseIslandProps decodes unicode escapes",
    raw: '{"label":"caf\\u00e9"}',
    expected: { label: "café" },
  },
])("$name", ({ raw, expected }) => {
  const result = parseIslandProps(raw);

  if (!result.ok) {
    throw new AssertionError(`expected ok, got ${result.error.message}`);
  }

  assertEquals(result.value, expected);
});

interface RejectedPropsCase {
  readonly name: string;
  readonly raw: string;
  readonly kind: "syntax" | "shape";
  readonly message?: string;
}

const shapeMessage = "island props must be a JSON object";

test.each<RejectedPropsCase>([
  { name: "parseIslandProps rejects an open brace", raw: "{", kind: "syntax" },
  {
    name: "parseIslandProps rejects whitespace only",
    raw: " ",
    kind: "syntax",
  },
  {
    name: "parseIslandProps rejects newline only",
    raw: "\n",
    kind: "syntax",
  },
  {
    name: "parseIslandProps rejects a missing value",
    raw: '{"a":}',
    kind: "syntax",
  },
  {
    name: "parseIslandProps rejects a trailing comma",
    raw: '{"a":1,}',
    kind: "syntax",
  },
  {
    name: "parseIslandProps rejects single quotes",
    raw: "{'a':1}",
    kind: "syntax",
  },
  {
    name: "parseIslandProps rejects an unterminated array",
    raw: "[1,",
    kind: "syntax",
  },
  {
    name: "parseIslandProps rejects bare identifiers",
    raw: "undefined",
    kind: "syntax",
  },
  {
    name: "parseIslandProps rejects NaN literals",
    raw: "NaN",
    kind: "syntax",
  },
  {
    name: "parseIslandProps rejects trailing text",
    raw: '{"a":1} trailing',
    kind: "syntax",
  },
  {
    name: "parseIslandProps rejects arrays",
    raw: "[]",
    kind: "shape",
    message: shapeMessage,
  },
  {
    name: "parseIslandProps rejects arrays of objects",
    raw: "[{}]",
    kind: "shape",
    message: shapeMessage,
  },
  {
    name: "parseIslandProps rejects null",
    raw: "null",
    kind: "shape",
    message: shapeMessage,
  },
  {
    name: "parseIslandProps rejects numbers",
    raw: "42",
    kind: "shape",
    message: shapeMessage,
  },
  {
    name: "parseIslandProps rejects negative numbers",
    raw: "-1",
    kind: "shape",
    message: shapeMessage,
  },
  {
    name: "parseIslandProps rejects true",
    raw: "true",
    kind: "shape",
    message: shapeMessage,
  },
  {
    name: "parseIslandProps rejects false",
    raw: "false",
    kind: "shape",
    message: shapeMessage,
  },
  {
    name: "parseIslandProps rejects strings",
    raw: '"text"',
    kind: "shape",
    message: shapeMessage,
  },
  {
    name: "parseIslandProps rejects empty strings",
    raw: '""',
    kind: "shape",
    message: shapeMessage,
  },
])("$name", ({ raw, kind, message }) => {
  const result = parseIslandProps(raw);

  if (result.ok) {
    throw new AssertionError("expected an error result");
  }

  assertEquals(result.error.kind, kind);
  assert(result.error.message.length > 0, "message should be non-empty");
  assertEquals(result.error.problems, [result.error.message]);

  if (message !== undefined) {
    assertEquals(result.error.message, message);
  }
});

test("parseIslandProps does not pollute object prototypes", () => {
  const result = parseIslandProps('{"__proto__":{"polluted":true}}');

  if (!result.ok) {
    throw new AssertionError(`expected ok, got ${result.error.message}`);
  }

  assertEquals(Object.keys(result.value), ["__proto__"]);
  assert(
    ({} as Record<string, unknown>).polluted === undefined,
    "Object.prototype should not be polluted",
  );
});

const fixtureBase = new URL("./fixtures/", import.meta.url).href;

function createIslandRoot(
  doc: MockDocument,
  props: string | null,
  name = "mount-island",
): MockElement {
  const root = doc.createElement("div");

  root.setAttribute("data-insular-island", name);

  if (props !== null) {
    root.setAttribute("data-insular-props", props);
  }

  doc.body.appendChild(root);
  return root;
}

interface MountAllValidCase {
  readonly name: string;
  readonly props: string | null;
  readonly expectedText: string;
}

test.each<MountAllValidCase>([
  {
    name: "mountAll mounts a root with absent props",
    props: null,
    expectedText: "{}",
  },
  {
    name: "mountAll mounts a root with empty props",
    props: "",
    expectedText: "{}",
  },
  {
    name: "mountAll mounts a root with valid props",
    props: '{"label":"hi"}',
    expectedText: '{"label":"hi"}',
  },
])("$name", async ({ props, expectedText }) => {
  const doc = new MockDocument();
  const root = createIslandRoot(doc, props);

  const errors = await captureAsyncErrors(() =>
    mountAll(asParent(doc), asDoc(doc), fixtureBase),
  );

  assertEquals(errors, []);
  assertEquals(root.textContent, expectedText);
  assertEquals(root.getAttribute("data-init-count"), "1");
});

interface MountAllInvalidCase {
  readonly name: string;
  readonly raw: string;
}

test.each<MountAllInvalidCase>([
  { name: "mountAll reports malformed JSON props", raw: "{" },
  { name: "mountAll reports array props", raw: "[]" },
  { name: "mountAll reports null props", raw: "null" },
  { name: "mountAll reports number props", raw: "42" },
])("$name and skips mounting", async ({ raw }) => {
  const doc = new MockDocument();
  const root = createIslandRoot(doc, raw);
  const parsed = parseIslandProps(raw);

  if (parsed.ok) {
    throw new AssertionError("expected invalid props fixture");
  }

  const errors = await captureAsyncErrors(() =>
    mountAll(asParent(doc), asDoc(doc), fixtureBase),
  );

  assertEquals(errors, [
    `insular: invalid props for island "mount-island": ${parsed.error.message}`,
  ]);
  assertEquals(root.textContent, "");
  assertEquals(root.getAttribute("data-init-count"), null);
});

interface SkippedRootCase {
  readonly name: string;
  readonly setAttribute: boolean;
  readonly value: string;
}

test.each<SkippedRootCase>([
  {
    name: "mountAll ignores roots without an island attribute",
    setAttribute: false,
    value: "",
  },
  {
    name: "mountAll ignores roots with an empty island name",
    setAttribute: true,
    value: "",
  },
])("$name", async ({ setAttribute, value }) => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  if (setAttribute) {
    root.setAttribute("data-insular-island", value);
  }

  doc.body.appendChild(root);

  const errors = await captureAsyncErrors(() =>
    mountAll(asParent(doc), asDoc(doc), fixtureBase),
  );

  assertEquals(errors, []);
  assertEquals(root.textContent, "");
  assertEquals(root.getAttribute("data-init-count"), null);
});

interface IdempotentMountCase {
  readonly name: string;
  readonly mount: (
    scope?: ParentNode,
    doc?: Document,
    base?: string,
  ) => Promise<void>;
}

test.each<IdempotentMountCase>([
  {
    name: "mountAll skips already mounted roots on a second call",
    mount: mountAll,
  },
  {
    name: "mountNew skips already mounted roots on a second call",
    mount: mountNew,
  },
])("$name", async ({ mount }) => {
  const doc = new MockDocument();
  const root = createIslandRoot(doc, '{"label":"hi"}');

  const errors = await captureAsyncErrors(async () => {
    await mount(asParent(doc), asDoc(doc), fixtureBase);
    await mount(asParent(doc), asDoc(doc), fixtureBase);
  });

  assertEquals(errors, []);
  assertEquals(root.getAttribute("data-init-count"), "1");
  assertEquals(root.textContent, '{"label":"hi"}');
});

test("mountNew mounts newly added roots without remounting existing ones", async () => {
  const doc = new MockDocument();
  const rootA = createIslandRoot(doc, '{"which":"a"}');
  let rootB: MockElement | null = null;

  const errors = await captureAsyncErrors(async () => {
    await mountAll(asParent(doc), asDoc(doc), fixtureBase);
    rootB = createIslandRoot(doc, '{"which":"b"}');
    await mountNew(asParent(doc), asDoc(doc), fixtureBase);
  });

  const createdB = required<MockElement>(rootB, "root B");

  assertEquals(errors, []);
  assertEquals(rootA.getAttribute("data-init-count"), "1");
  assertEquals(rootA.textContent, '{"which":"a"}');
  assertEquals(createdB.getAttribute("data-init-count"), "1");
  assertEquals(createdB.textContent, '{"which":"b"}');
});

test("mountNew skips islands nested inside a mounted island subtree after a swap", async () => {
  const doc = new MockDocument();
  const outer = createIslandRoot(doc, '{"which":"outer"}');

  const errors = await captureAsyncErrors(async () => {
    await mountAll(asParent(doc), asDoc(doc), fixtureBase);

    const nested = doc.createElement("div");
    nested.setAttribute("data-insular-island", "mount-island");
    nested.setAttribute("data-insular-props", '{"which":"nested"}');
    outer.appendChild(nested);

    const sibling = doc.createElement("div");
    sibling.setAttribute("data-insular-island", "mount-island");
    sibling.setAttribute("data-insular-props", '{"which":"sibling"}');
    doc.body.appendChild(sibling);

    await mountNew(asParent(doc), asDoc(doc), fixtureBase);
    await mountNew(asParent(doc), asDoc(doc), fixtureBase);

    const nestedRoot = outer.children[0];

    assertEquals(nestedRoot?.getAttribute("data-init-count"), null);
    assertEquals(sibling.getAttribute("data-init-count"), "1");
    assertEquals(outer.getAttribute("data-init-count"), "1");
  });

  assertEquals(errors, []);
  assertEquals(outer.textContent, '{"which":"outer"}');
});

test("mountNew skips marker ranges nested inside a mounted island subtree", async () => {
  const doc = new MockDocument();
  const outer = createIslandRoot(doc, '{"which":"outer"}');

  const errors = await captureAsyncErrors(async () => {
    await mountAll(asParent(doc), asDoc(doc), fixtureBase);

    const start = doc.createComment("insular-island");
    const first = doc.createElement("p");
    first.setAttribute("data-insular-island", "mount-island");
    first.setAttribute("data-insular-props", '{"which":"ranged"}');
    const second = doc.createElement("span");
    second.setAttribute("data-insular-island", "mount-island");
    second.setAttribute("data-insular-props", '{"which":"ranged"}');
    const end = doc.createComment("/insular-island");

    for (const node of [start, first, second, end]) {
      outer.appendChild(node);
    }

    await mountNew(asParent(doc), asDoc(doc), fixtureBase);

    assertEquals(first.getAttribute("data-init-count"), null);
    assertEquals(second.getAttribute("data-init-count"), null);
  });

  assertEquals(errors, []);
  assertEquals(outer.getAttribute("data-init-count"), "1");
});

test("createIsland hydrates a stamped component root in place and patches updates", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  root.setAttribute("data-insular-component", "host");
  root.setAttribute("data-insular-island", "host");
  const serverChild = doc.createElement("p");
  serverChild.textContent = "hi";
  root.appendChild(serverChild);
  doc.body.appendChild(root);

  const module: IslandModule<
    Record<string, never>,
    { label: string },
    { type: "ping" }
  > = {
    init: () => [{ label: "hi" }, none()],
    update: (_msg, model) => [{ label: `${model.label}!` }, none()],
    view: (model) => h("div", { class: "host" }, [h("p", {}, model.label)]),
    listen: () => [on("click", () => ({ type: "ping" }))],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  assertEquals(root.childNodes.length, 1);
  assertEquals(root.textContent, "hi");

  root.dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(root.childNodes.length, 1);
  assertEquals(root.textContent, "hi!");
});

test("createIsland fills an empty stamped component root from the view", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  root.setAttribute("data-insular-component", "host");

  const module: IslandModule<
    Record<string, never>,
    Record<string, never>,
    never
  > = {
    init: () => [{}, none()],
    update: (_msg, model) => [model, none()],
    view: () => h("div", { class: "host" }, [h("p", {}, "empty")]),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  assertEquals(root.textContent, "empty");
});

test("createIsland mounts and patches a fragment view at the root", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  const module: IslandModule<
    Record<string, never>,
    { items: string[] },
    { type: "reverse" }
  > = {
    init: () => [{ items: ["a", "b"] }, none()],
    update: (_msg, model) => [{ items: [...model.items].reverse() }, none()],
    view: (model) =>
      fragment(
        ...model.items.map((id) => h("li", { key: id }, id)),
        h("button", {}, "reverse"),
      ),
    listen: () => [on("click", () => ({ type: "reverse" }))],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  assertEquals(root.childNodes.length, 3);
  const first = root.childNodes[0];
  const second = root.childNodes[1];
  const button = root.childNodes[2];

  assertEquals(first.textContent, "a");
  assertEquals(second.textContent, "b");
  assertEquals(button.textContent, "reverse");

  root.dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(root.childNodes.length, 3);
  assertSame(root.childNodes[0], second);
  assertSame(root.childNodes[1], first);
  assertSame(root.childNodes[2], button);
  assertEquals(root.childNodes[0].textContent, "b");
  assertEquals(root.childNodes[1].textContent, "a");
});

test("createIsland replaces prefilled root markup with fragment children", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  const oldChild = doc.createElement("p");
  oldChild.textContent = "old";
  root.appendChild(oldChild);

  const module: IslandModule<
    Record<string, never>,
    Record<string, never>,
    never
  > = {
    init: () => [{}, none()],
    update: (_msg, model) => [model, none()],
    view: () => fragment(h("p", {}, "new"), h("span", {}, "more")),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  assertEquals(root.childNodes.length, 2);
  assertEquals(root.childNodes[0].textContent, "new");
  assertEquals(root.childNodes[1].textContent, "more");
  assertEquals(oldChild.parentNode, null);
});

test("createIsland fills an empty stamped component root with fragment children", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  root.setAttribute("data-insular-component", "host");

  const module: IslandModule<
    Record<string, never>,
    Record<string, never>,
    never
  > = {
    init: () => [{}, none()],
    update: (_msg, model) => [model, none()],
    view: () => fragment(h("p", {}, "a"), fragment(h("span", {}, "b"))),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  assertEquals(root.childNodes.length, 2);
  assertEquals(root.childNodes[0].nodeName, "P");
  assertEquals(root.childNodes[0].textContent, "a");
  assertEquals(root.childNodes[1].nodeName, "SPAN");
  assertEquals(root.childNodes[1].textContent, "b");
});

test("createIsland hydrates a stamped component root with a fragment view and patches it", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  root.setAttribute("data-insular-component", "host");
  const serverA = doc.createElement("li");
  serverA.textContent = "A";
  const serverB = doc.createElement("li");
  serverB.textContent = "B";
  root.appendChild(serverA);
  root.appendChild(serverB);

  const module: IslandModule<
    Record<string, never>,
    { items: Array<[string, string]> },
    { type: "swap" }
  > = {
    init: () => [
      {
        items: [
          ["a", "A"],
          ["b", "B"],
        ],
      },
      none(),
    ],
    update: (_msg, _model) => [
      {
        items: [
          ["b", "B2"],
          ["a", "A2"],
        ],
      },
      none(),
    ],
    view: (model) =>
      fragment(
        ...model.items.map(([id, label]) => h("li", { key: id }, label)),
      ),
    listen: () => [on("click", () => ({ type: "swap" }))],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  assertEquals(root.childNodes.length, 2);
  assertSame(root.childNodes[0], serverA);
  assertSame(root.childNodes[1], serverB);
  assertEquals(root.textContent, "AB");

  root.dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(root.childNodes.length, 2);
  assertSame(root.childNodes[0], serverB);
  assertSame(root.childNodes[1], serverA);
  assertEquals(root.childNodes[0].textContent, "B2");
  assertEquals(root.childNodes[1].textContent, "A2");
});

test("createIsland removes stamped component root children when a fragment view empties", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  root.setAttribute("data-insular-component", "host");
  const serverP = doc.createElement("p");
  serverP.textContent = "server";
  root.appendChild(serverP);

  const module: IslandModule<
    Record<string, never>,
    { open: boolean },
    { type: "close" }
  > = {
    init: () => [{ open: true }, none()],
    update: (_msg, _model) => [{ open: false }, none()],
    view: (model) =>
      model.open
        ? fragment(h("p", {}, "open"), h("span", {}, "more"))
        : fragment(),
    listen: () => [on("click", () => ({ type: "close" }))],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  assertEquals(root.childNodes.length, 1);
  assertSame(root.childNodes[0], serverP);

  root.dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(root.childNodes.length, 0);
  assertEquals(serverP.parentNode, null);
});

test("createIslandRange hydrates sibling roots between markers and patches in place", () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const before = doc.createElement("em");
  before.textContent = "before";
  const start = doc.createComment("insular-island");
  const first = doc.createElement("p");
  first.textContent = "A";
  first.setAttribute("id", "first");
  first.setAttribute("data-insular-component", "pairs");
  first.setAttribute("data-insular-island", "pairs");
  const second = doc.createElement("span");
  second.textContent = "B";
  second.setAttribute("id", "second");
  second.setAttribute("data-insular-component", "pairs");
  second.setAttribute("data-insular-island", "pairs");
  const end = doc.createComment("/insular-island");
  const after = doc.createElement("strong");
  after.textContent = "after";

  for (const node of [before, start, first, second, end, after]) {
    container.appendChild(node);
  }

  doc.body.appendChild(container);

  type Model = { readonly labels: [string, string]; readonly count: number };
  type Msg = { readonly type: "swap" };
  const module: IslandModule<Record<string, never>, Model, Msg> = {
    init: () => [{ labels: ["A", "B"], count: 0 }, none()],
    update: (_msg, model) => [
      {
        labels: [`${model.labels[1]}!`, `${model.labels[0]}!`],
        count: model.count + 1,
      },
      none(),
    ],
    view: (model) =>
      fragment(
        h("p", { key: "first", id: "first" }, model.labels[0]),
        h("span", { key: "second", id: "second" }, model.labels[1]),
      ),
    listen: () => [on("click", () => ({ type: "swap" }))],
    mounted: (_model, root) => {
      root.setAttribute("data-mounted", "yes");
      assertSame(root.querySelector("#second"), asElement(second));
      assertSame(root.querySelector("#first"), asElement(first));
      assertEquals(root.querySelector("#outside"), null);
      assertEquals(root.contains(first as unknown as Node), true);
      assertEquals(root.contains(before as unknown as Node), false);
    },
  };

  const outside = doc.createElement("div");
  outside.setAttribute("id", "outside");
  doc.body.appendChild(outside);

  const destroy = createIslandRange(
    module,
    start as unknown as Node,
    end as unknown as Node,
    {},
    asDoc(doc),
  );

  assertEquals(container.childNodes.length, 6);
  assertSame(container.childNodes[0], before);
  assertSame(container.childNodes[4], end);
  assertSame(container.childNodes[5], after);
  assertEquals(first.getAttribute("data-mounted"), "yes");
  assertEquals(first.textContent, "A");
  assertEquals(second.textContent, "B");

  first.dispatchEvent(new MockEvent("click", { bubbles: true }));

  assertEquals(first.textContent, "B!");
  assertEquals(second.textContent, "A!");
  assertSame(container.childNodes[2], first);
  assertSame(container.childNodes[3], second);
  assertSame(container.childNodes[0], before);
  assertSame(container.childNodes[5], after);

  before.dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(first.textContent, "B!");
  destroy();
});

test("createIslandRange fills an empty marker range and clears it when the view empties", () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const start = doc.createComment("insular-island");
  const end = doc.createComment("/insular-island");
  container.appendChild(start);
  container.appendChild(end);
  doc.body.appendChild(container);

  type Msg = { readonly type: "clear" };
  const module: IslandModule<
    Record<string, never>,
    { readonly label: string | null },
    Msg
  > = {
    init: () => [{ label: "new" }, none()],
    update: () => [{ label: null }, none()],
    view: (model) =>
      model.label === null
        ? fragment()
        : fragment(
            h("p", { class: "a" }, model.label),
            h("span", null, model.label),
          ),
    listen: () => [on("click", () => ({ type: "clear" }))],
  };

  createIslandRange(
    module,
    start as unknown as Node,
    end as unknown as Node,
    {},
    asDoc(doc),
  );

  assertEquals(container.childNodes.length, 4);
  assertEquals(container.childNodes[1].textContent, "new");
  assertEquals(container.childNodes[2].nodeName, "SPAN");

  (container.childNodes[1] as unknown as MockElement).dispatchEvent(
    new MockEvent("click", { bubbles: true }),
  );
  assertEquals(container.childNodes.length, 2);
  assertSame(container.childNodes[0], start);
  assertSame(container.childNodes[1], end);
});

test("createIslandRange rejects detached markers without mounting", () => {
  const doc = new MockDocument();
  const start = doc.createComment("insular-island");
  const end = doc.createComment("/insular-island");
  let mounted = false;
  const module: IslandModule<
    Record<string, never>,
    Record<string, never>,
    never
  > = {
    init: () => {
      mounted = true;
      return [{}, none()];
    },
    update: (_msg, model) => [model, none()],
    view: () => fragment(),
  };

  const destroy = createIslandRange(
    module,
    start as unknown as Node,
    end as unknown as Node,
    {},
    asDoc(doc),
  );

  destroy();
  assertEquals(mounted, false);
});

test("mountAll mounts a wrapper-free marker range once and skips continuation roots", async () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const start = doc.createComment("insular-island");
  const first = doc.createElement("p");
  first.setAttribute("data-insular-island", "mount-island");
  first.setAttribute("data-insular-props", '{"label":"hi"}');
  first.setAttribute("data-insular-component", "mount-island");
  first.textContent = "hi";
  const second = doc.createElement("span");
  second.setAttribute("data-insular-island", "mount-island");
  second.setAttribute("data-insular-props", '{"label":"hi"}');
  second.setAttribute("data-insular-component", "mount-island");
  second.textContent = "hi";
  const end = doc.createComment("/insular-island");

  for (const node of [start, first, second, end]) {
    container.appendChild(node);
  }

  doc.body.appendChild(container);

  const errors = await captureAsyncErrors(async () => {
    await mountAll(asParent(doc), asDoc(doc), fixtureBase);
    await mountAll(asParent(doc), asDoc(doc), fixtureBase);
  });

  assertEquals(errors, []);
  assertEquals(first.getAttribute("data-init-count"), "1");
  assertEquals(second.getAttribute("data-init-count"), null);
  assertEquals(container.childNodes.length, 4);
});

test("mountAll reports malformed props for marker ranges once and skips them", async () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const start = doc.createComment("insular-island");
  const first = doc.createElement("p");
  first.setAttribute("data-insular-island", "mount-island");
  first.setAttribute("data-insular-props", "{");
  const end = doc.createComment("/insular-island");

  for (const node of [start, first, end]) {
    container.appendChild(node);
  }

  doc.body.appendChild(container);

  const errors = await captureAsyncErrors(async () => {
    await mountAll(asParent(doc), asDoc(doc), fixtureBase);
    await mountAll(asParent(doc), asDoc(doc), fixtureBase);
  });

  assertEquals(errors.length, 1);
  assert(errors[0].includes("invalid props"), errors[0]);
  assertEquals(first.getAttribute("data-init-count"), null);
});

test("collectIslandRanges keeps only stamped roots inside markers", () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const start = doc.createComment("insular-island");
  const unstamped = doc.createElement("div");
  unstamped.textContent = "plain";
  const empty = doc.createElement("aside");
  empty.setAttribute("data-insular-island", "");
  const first = doc.createElement("p");
  first.setAttribute("data-insular-island", "mount-island");
  first.setAttribute("data-insular-props", '{"label":"hi"}');
  const second = doc.createElement("span");
  second.setAttribute("data-insular-island", "mount-island");
  const end = doc.createComment("/insular-island");

  for (const node of [start, unstamped, empty, first, second, end]) {
    container.appendChild(node);
  }

  doc.body.appendChild(container);
  const groups = collectIslandRanges(asParent(doc));

  assertEquals(groups.length, 1);
  assertSame(groups[0].start, start as unknown as Node);
  assertSame(groups[0].end, end as unknown as Node);
  assertEquals(groups[0].roots.length, 2);
  assertSame(groups[0].roots[0], first as unknown as Element);
  assertSame(groups[0].roots[1], second as unknown as Element);
  assertEquals(groups[0].name, "mount-island");
  assertEquals(groups[0].props, '{"label":"hi"}');
});

test.each<{ name: string; nodes: string; expected: number }>([
  {
    name: "a range with only unstamped elements is ignored",
    nodes: "start,unstamped,end",
    expected: 0,
  },
  {
    name: "a range with an empty stamp is ignored",
    nodes: "start,empty,end",
    expected: 0,
  },
  {
    name: "a stray end before a balanced range keeps scanning",
    nodes: "end,start,stamped,end",
    expected: 1,
  },
  {
    name: "an unclosed start is ignored",
    nodes: "start,stamped",
    expected: 0,
  },
  {
    name: "nested same-parent markers close the newest start only",
    nodes: "start,stamped,start,stamped,end,stamped,end",
    expected: 1,
  },
])("collectIslandRanges marker scan: $name", ({ nodes, expected }) => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  let start: MockComment | null = null;

  for (const rawLabel of nodes.split(",")) {
    const label = rawLabel.trim();

    if (label === "start") {
      const comment = doc.createComment("insular-island");
      start ??= comment;
      container.appendChild(comment);
      continue;
    }

    if (label === "end") {
      container.appendChild(doc.createComment("/insular-island"));
      continue;
    }

    const element = doc.createElement(label === "stamped" ? "p" : "aside");

    if (label === "stamped") {
      element.setAttribute("data-insular-island", "scan-island");
    }

    if (label === "empty") {
      element.setAttribute("data-insular-island", "");
    }

    container.appendChild(element);
  }

  doc.body.appendChild(container);
  const groups = collectIslandRanges(asParent(doc));

  assertEquals(groups.length, expected);
  const nested = nodes.startsWith("start,stamped,start,stamped,end");
  if (nested && groups[0]) {
    const innerStart = container.childNodes[2] as unknown as Node;
    assertSame(groups[0].start, innerStart);
    assert(groups[0].start !== (start as unknown as Node));
    assertEquals(groups[0].roots.length, 1);
  }
});

test("collectIslandRanges ignores stray ends inside nested elements", () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const start = doc.createComment("insular-island");
  const stamped = doc.createElement("p");
  stamped.setAttribute("data-insular-island", "outer-island");
  const nested = doc.createElement("div");
  const strayEnd = doc.createComment("/insular-island");
  nested.appendChild(strayEnd);
  const end = doc.createComment("/insular-island");

  for (const node of [start, stamped, nested, end]) {
    container.appendChild(node);
  }

  doc.body.appendChild(container);
  const groups = collectIslandRanges(asParent(doc));

  assertEquals(groups.length, 1);
  assertSame(groups[0].start, start as unknown as Node);
  assertSame(groups[0].end, end as unknown as Node);
  assertEquals(groups[0].roots.length, 1);
  assertSame(groups[0].roots[0], stamped as unknown as Element);
});

test("mountAll ignores unstamped siblings inside marker ranges", async () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const start = doc.createComment("insular-island");
  const unstamped = doc.createElement("div");
  unstamped.textContent = "plain";
  const stamped = doc.createElement("p");
  stamped.setAttribute("data-insular-island", "mount-island");
  stamped.setAttribute("data-insular-props", '{"label":"hi"}');
  stamped.setAttribute("data-insular-component", "mount-island");
  const end = doc.createComment("/insular-island");

  for (const node of [start, unstamped, stamped, end]) {
    container.appendChild(node);
  }

  doc.body.appendChild(container);
  const errors = await captureAsyncErrors(() =>
    mountAll(asParent(doc), asDoc(doc), fixtureBase),
  );

  assertEquals(errors, []);
  assertEquals(stamped.getAttribute("data-init-count"), "1");
  assertEquals(unstamped.getAttribute("data-init-count"), null);
});

test("createRangeRoot reads across the range and writes the primary root", () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const start = doc.createComment("insular-island");
  const unstamped = doc.createElement("em");
  const first = doc.createElement("p");
  first.setAttribute("data-insular-island", "range-island");
  const second = doc.createElement("span");
  second.setAttribute("data-insular-island", "range-island");
  second.setAttribute("data-other", "second");
  const end = doc.createComment("/insular-island");

  for (const node of [start, unstamped, first, second, end]) {
    container.appendChild(node);
  }

  doc.body.appendChild(container);
  const root = createRangeRoot(
    start as unknown as Node,
    end as unknown as Node,
    asElement(container),
  );

  assertEquals(root.getAttribute("data-other"), "second");
  assertEquals(root.getAttribute("data-flag"), null);
  root.setAttribute("data-flag", "yes");
  assertEquals(unstamped.getAttribute("data-flag"), null);
  assertEquals(first.getAttribute("data-flag"), "yes");
  assertEquals(second.getAttribute("data-flag"), null);
  assertEquals(root.getAttribute("data-flag"), "yes");
  assertEquals(root.hasAttribute("data-flag"), true);

  const emptyContainer = doc.createElement("div");
  const emptyStart = doc.createComment("insular-island");
  const emptyEnd = doc.createComment("/insular-island");
  emptyContainer.appendChild(emptyStart);
  emptyContainer.appendChild(emptyEnd);
  doc.body.appendChild(emptyContainer);
  const emptyRoot = createRangeRoot(
    emptyStart as unknown as Node,
    emptyEnd as unknown as Node,
    asElement(emptyContainer),
  );
  emptyRoot.setAttribute("data-flag", "yes");
  assertEquals(emptyRoot.getAttribute("data-flag"), null);
});
