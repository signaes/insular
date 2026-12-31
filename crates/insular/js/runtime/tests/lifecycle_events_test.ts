/**
 * Tests for TSX component lifecycle hooks and declared delegated events.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
import {
  componentEventListeners,
  lifecycleHook,
  mountTsxComponent,
  seedIslandState,
  transitionEvent,
  transitionOutcome,
  type ActionMessage,
  type LifecycleHooks,
  type TsxComponent,
} from "../src/component.ts";
import { emitEvent } from "../src/effects.ts";
import {
  createIsland,
  none,
  type IslandModule,
  type Listen,
} from "../src/island.ts";
import { fragment, h } from "../src/vdom.ts";
import {
  MockCustomEvent,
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

function generatedModule<Props, State>(
  component: TsxComponent<Props, State>,
): IslandModule<Props, { props: Props; state: State }, ActionMessage> {
  return {
    init: (props) => [seedIslandState(component, props), none()],
    update: (msg, model) => {
      const transition = component.transitions[msg.action];

      if (!transition) {
        return [model, none()];
      }

      const outcome = transitionOutcome(
        transition({
          state: model.state,
          props: model.props,
          event: msg.event as Event,
          ...(msg.arg !== undefined ? { arg: msg.arg } : {}),
        }),
      );

      return [
        outcome.kind === "state" ? { ...model, state: outcome.state } : model,
        transitionEvent(outcome),
      ];
    },
    view: (model) =>
      component.render({ props: model.props, state: model.state }),
    listen: () => componentEventListeners(component),
    mounted: (model, root, send) =>
      lifecycleHook(
        component,
        "mount",
        model.props,
        model.state,
        undefined,
        root,
        send,
      ),
    updated: (model, previous, root, send) =>
      lifecycleHook(
        component,
        "updated",
        model.props,
        model.state,
        previous.state,
        root,
        send,
      ),
    unmounted: (model, root, send) => {
      lifecycleHook(
        component,
        "unmount",
        model.props,
        model.state,
        undefined,
        root,
        send,
      );
    },
  };
}

interface Mounted<State> {
  readonly getState: () => State;
  readonly destroy: () => void;
}

type MountPath = "component" | "island module";

function mountPath<Props, State>(
  path: MountPath,
  component: TsxComponent<Props, State>,
  doc: MockDocument,
  root: MockElement,
  props: Props,
): Mounted<State> {
  if (path === "component") {
    const mounted = mountTsxComponent(component, asElement(root), props, {
      doc: asDoc(doc),
    });

    return { getState: mounted.getState, destroy: mounted.destroy };
  }

  const module = generatedModule(component);
  let state = seedIslandState(component, props).state;
  const originalUpdate = module.update;
  const wrapped: IslandModule<
    Props,
    { props: Props; state: State },
    ActionMessage
  > = {
    ...module,
    update: (msg, model) => {
      const next = originalUpdate(msg, model, { root: asElement(root) });

      state = next[0].state;
      return next;
    },
  };

  const destroy = createIsland(wrapped, asElement(root), props, asDoc(doc));

  return { getState: () => state, destroy };
}

type CounterProps = { readonly label: string };
type CounterState = { readonly count: number };

interface LifecycleHarness {
  readonly order: string[];
  readonly events: string[];
  readonly root: MockElement;
  readonly dispatch: (action: string, arg?: unknown) => void;
  readonly getState: () => CounterState;
  readonly destroy: () => void;
}

function makeLifecycleHarness(
  path: MountPath,
  options: { readonly bridge?: boolean; readonly malformed?: boolean } = {},
): LifecycleHarness {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const order: string[] = [];
  const events: string[] = [];
  let dispatchFn: ((action: string, arg?: unknown) => void) | null = null;

  const hooks: LifecycleHooks<CounterProps, CounterState> = {
    mount: (ctx) => {
      dispatchFn = ctx.dispatch;
      order.push(
        `mount:${ctx.props.label}:${ctx.state.count}:${ctx.root.textContent}`,
      );

      if (!options.bridge) {
        ctx.dispatch("increment", { by: 2 });
      }

      return () => order.push("mount-cleanup");
    },
    updated: (ctx) => {
      order.push(
        `updated:${ctx.previousState.count}->${ctx.state.count}:${ctx.root.textContent}`,
      );

      return () => order.push("updated-cleanup");
    },
    unmount: (ctx) => {
      order.push(`unmount:${ctx.state.count}:${ctx.root.textContent}`);
    },
  };

  const component: TsxComponent<CounterProps, CounterState> = {
    name: "lifecycle-counter",
    state: {
      initial: { count: 0 },
      variants: [{ count: 0 }],
    },
    transitions: {
      increment: ({ state, arg, event }) => {
        const by =
          typeof arg === "object" && arg !== null && "by" in arg
            ? Number((arg as { by: unknown }).by)
            : 1;

        order.push(
          `transition:${by}:${event.type}:${event.target !== undefined}`,
        );
        events.push("transition");

        return {
          state: { count: state.count + by },
          effects: [emitEvent("after", { count: state.count + by })],
        };
      },
      open: () => ({
        bridge: { target: "#panel", swap: "innerHTML", history: "push" },
        effects: [emitEvent("after", { bridge: true })],
      }),
    },
    render: ({ state }) => h("p", { class: "count" }, String(state.count)),
  };

  if (options.malformed) {
    (
      component as unknown as {
        lifecycle: Record<string, unknown>;
      }
    ).lifecycle = {
      mount: "not-a-function",
      updated: 42,
    };
  } else {
    (
      component as { lifecycle?: LifecycleHooks<CounterProps, CounterState> }
    ).lifecycle = hooks;
  }

  root.addEventListener("after", (event) => {
    order.push(`effect:${(event as CustomEvent).detail.count ?? "none"}`);
    events.push("effect");
  });

  const mounted = mountPath(path, component, doc, root, { label: "C" });

  return {
    order,
    events,
    root,
    dispatch: (action, arg) => {
      if (!dispatchFn) {
        throw new Error("lifecycle did not receive dispatch");
      }

      dispatchFn(action, arg);
    },
    getState: mounted.getState,
    destroy: () => {
      mounted.destroy();
      mounted.destroy();
    },
  };
}

test.each<{ readonly name: string; readonly path: MountPath }>([
  { name: "mountTsxComponent path", path: "component" },
  { name: "generated island module path", path: "island module" },
])("$name runs lifecycle hooks in order and cleans up", ({ path }) => {
  const harness = makeLifecycleHarness(path);

  assertEquals(harness.order, [
    "mount:C:0:0",
    "transition:2:insular:dispatch:true",
    "updated:0->2:2",
    "effect:2",
  ]);
  assertEquals(harness.getState(), { count: 2 });

  harness.dispatch("increment", { by: 1 });
  assertEquals(harness.order.slice(4), [
    "transition:1:insular:dispatch:true",
    "updated-cleanup",
    "updated:2->3:3",
    "effect:3",
  ]);
  assertEquals(harness.getState(), { count: 3 });

  harness.destroy();
  assertEquals(harness.order.slice(8), [
    "unmount:3:3",
    "updated-cleanup",
    "mount-cleanup",
  ]);

  if (path === "component") {
    assertEquals(harness.root.childNodes.length, 0);
  }
});

test.each<{ readonly name: string; readonly path: MountPath }>([
  { name: "mountTsxComponent path", path: "component" },
  { name: "generated island module path", path: "island module" },
])("$name skips updated for bridge outcomes and runs effects", ({ path }) => {
  const harness = makeLifecycleHarness(path, { bridge: true });

  assertEquals(harness.order, ["mount:C:0:0"]);

  harness.dispatch("open");
  assertEquals(harness.order, ["mount:C:0:0", "effect:none"]);

  harness.destroy();
  assertEquals(harness.order, [
    "mount:C:0:0",
    "effect:none",
    "unmount:0:0",
    "mount-cleanup",
  ]);
});

test.each<{ readonly name: string; readonly path: MountPath }>([
  { name: "mountTsxComponent path", path: "component" },
  { name: "generated island module path", path: "island module" },
])("$name ignores malformed lifecycle hooks", ({ path }) => {
  const harness = makeLifecycleHarness(path, { malformed: true });

  assertEquals(harness.order, []);
  harness.destroy();
  assertEquals(harness.order, []);

  if (path === "component") {
    assertEquals(harness.root.childNodes.length, 0);
  }
});

interface LifecycleHookCase {
  readonly name: string;
  readonly component: unknown;
  readonly hook: "mount" | "updated" | "unmount";
  readonly expected: unknown;
}

test.each<LifecycleHookCase>([
  {
    name: "lifecycleHook ignores a missing lifecycle object",
    component: {},
    hook: "mount",
    expected: undefined,
  },
  {
    name: "lifecycleHook ignores a missing hook",
    component: { lifecycle: { mount: () => "ran" } },
    hook: "updated",
    expected: undefined,
  },
  {
    name: "lifecycleHook ignores a non-function hook",
    component: { lifecycle: { mount: "nope" } },
    hook: "mount",
    expected: undefined,
  },
  {
    name: "lifecycleHook returns the hook result",
    component: { lifecycle: { mount: () => "ran" } },
    hook: "mount",
    expected: "ran",
  },
  {
    name: "lifecycleHook ignores non-object lifecycle values",
    component: { lifecycle: null },
    hook: "unmount",
    expected: undefined,
  },
])("$name", ({ component, hook, expected }) => {
  const send = () => {};
  const result = lifecycleHook(
    component as Partial<Pick<TsxComponent<unknown, unknown>, "lifecycle">>,
    hook,
    {},
    {},
    undefined,
    asElement(new MockDocument().createElement("div")),
    send,
  );

  assertEquals(result, expected);
});

test("lifecycleHook dispatch forwards action and arg through send", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  const sent: ActionMessage[] = [];
  const component = {
    lifecycle: {
      mount: (ctx: { dispatch: (action: string, arg?: unknown) => void }) => {
        ctx.dispatch("first");
        ctx.dispatch("second", { value: 2 });
      },
    },
  };

  lifecycleHook(
    component as Partial<Pick<TsxComponent<unknown, unknown>, "lifecycle">>,
    "mount",
    {},
    {},
    undefined,
    asElement(root),
    (message) => sent.push(message),
  );
  assertEquals(
    sent.map((message) => ({
      action: message.action,
      arg: message.arg,
      eventType: message.event?.type,
    })),
    [
      { action: "first", arg: undefined, eventType: "insular:dispatch" },
      {
        action: "second",
        arg: { value: 2 },
        eventType: "insular:dispatch",
      },
    ],
  );
});

type EventsState = {
  readonly count: number;
  readonly log: readonly string[];
};

function eventComponent(
  log: Array<{
    readonly action: string;
    readonly event: string;
    readonly target: string;
    readonly arg: unknown;
  }>,
): TsxComponent<Record<string, never>, EventsState> {
  return {
    name: "event-rows",
    state: {
      initial: { count: 0, log: [] },
      variants: [{ count: 0, log: [] }],
    },
    events: {
      dragstart: { selector: ".row", action: "dragStart" },
      drop: { selector: ".row", action: "drop" },
      "selection:change": { selector: ".row", action: "changed" },
      scroll: { selector: ".list", action: "scrolled" },
      ping: "ping",
    },
    transitions: {
      dragStart: ({ state, event }) => {
        log.push({
          action: "dragStart",
          event: event.type,
          target: (event.target as Element).getAttribute("class") ?? "",
          arg: undefined,
        });

        return { count: state.count + 1, log: state.log };
      },
      drop: ({ state, event }) => {
        log.push({
          action: "drop",
          event: event.type,
          target: (event.target as Element).getAttribute("class") ?? "",
          arg: undefined,
        });

        return { count: state.count + 1, log: state.log };
      },
      changed: ({ state, event, arg }) => {
        log.push({
          action: "changed",
          event: event.type,
          target: (event.target as Element).getAttribute("class") ?? "",
          arg,
        });

        return { count: state.count + 1, log: state.log };
      },
      scrolled: ({ state, event }) => {
        log.push({
          action: "scrolled",
          event: event.type,
          target: (event.target as Element).getAttribute("class") ?? "",
          arg: undefined,
        });

        return { count: state.count + 1, log: state.log };
      },
      ping: ({ state, event }) => {
        log.push({
          action: "ping",
          event: event.type,
          target: (event.target as Element).getAttribute("class") ?? "",
          arg: undefined,
        });

        return { count: state.count + 1, log: state.log };
      },
    },
    render: ({ state }) =>
      fragment(
        h("p", { class: "count" }, String(state.count)),
        h("div", { class: "list" }, [
          h("div", { class: "row" }, [
            h("button", { class: "handle" }, "drag"),
          ]),
          h("div", { class: "row second" }, "row"),
        ]),
        h("div", { class: "outside" }, "outside"),
      ),
  };
}

test.each<{ readonly name: string; readonly path: MountPath }>([
  { name: "mountTsxComponent path", path: "component" },
  { name: "generated island module path", path: "island module" },
])("$name delegates declared native, scroll and custom events", ({ path }) => {
  const log: Array<{
    readonly action: string;
    readonly event: string;
    readonly target: string;
    readonly arg: unknown;
  }> = [];
  const component = eventComponent(log);
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const mounted = mountPath(path, component, doc, root, {});
  const row = root.querySelector(".row") as unknown as MockElement;
  const handle = root.querySelector(".handle") as unknown as MockElement;
  const list = root.querySelector(".list") as unknown as MockElement;
  const outside = root.querySelector(".outside") as unknown as MockElement;

  handle.dispatchEvent(new MockEvent("dragstart", { bubbles: true }));
  handle.dispatchEvent(new MockEvent("drop", { bubbles: true }));
  row.dispatchEvent(
    new MockCustomEvent("selection:change", {
      bubbles: true,
      detail: { id: 7 },
    }),
  );
  row.dispatchEvent(
    new MockCustomEvent("selection:change", {
      bubbles: true,
      detail: null,
    }),
  );
  list.dispatchEvent(new MockEvent("scroll", { bubbles: false }));
  row.dispatchEvent(new MockEvent("ping", { bubbles: true }));
  outside.dispatchEvent(new MockEvent("dragstart", { bubbles: true }));
  row.dispatchEvent(new MockEvent("unknown", { bubbles: true }));

  assertEquals(log, [
    {
      action: "dragStart",
      event: "dragstart",
      target: "handle",
      arg: undefined,
    },
    { action: "drop", event: "drop", target: "handle", arg: undefined },
    {
      action: "changed",
      event: "selection:change",
      target: "row",
      arg: { id: 7 },
    },
    {
      action: "changed",
      event: "selection:change",
      target: "row",
      arg: null,
    },
    { action: "scrolled", event: "scroll", target: "list", arg: undefined },
    { action: "ping", event: "ping", target: "row", arg: undefined },
  ]);
  assertEquals(mounted.getState().count, 6);

  mounted.destroy();
  row.dispatchEvent(new MockEvent("dragstart", { bubbles: true }));
  assertEquals(log.length, 6);
});

test.each<{ readonly name: string; readonly path: MountPath }>([
  { name: "mountTsxComponent path", path: "component" },
  { name: "generated island module path", path: "island module" },
])("$name passes arg only for declared custom events", ({ path }) => {
  const seen: Array<{ action: string; arg: unknown; hasDetail: boolean }> = [];
  const component: TsxComponent<Record<string, never>, { count: number }> = {
    name: "detail-events",
    state: { initial: { count: 0 }, variants: [{ count: 0 }] },
    events: { activate: "activate", "selection:change": "changed" },
    transitions: {
      activate: ({ state, event, arg }) => {
        seen.push({ action: "activate", arg, hasDetail: "detail" in event });
        return { count: state.count + 1 };
      },
      changed: ({ state, event, arg }) => {
        seen.push({ action: "changed", arg, hasDetail: "detail" in event });
        return { count: state.count + 1 };
      },
    },
    render: ({ state }) =>
      h("button", { class: "target" }, String(state.count)),
  };
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const mounted = mountPath(path, component, doc, root, {});
  const target = root.querySelector(".target") as unknown as MockElement;
  const nativeLike = new MockEvent("activate", { bubbles: true });
  Object.assign(nativeLike, { detail: 0 });
  target.dispatchEvent(nativeLike);
  target.dispatchEvent(
    new MockCustomEvent("selection:change", { bubbles: true, detail: 0 }),
  );
  target.dispatchEvent(
    new MockCustomEvent("selection:change", {
      bubbles: true,
      detail: { id: 7 },
    }),
  );
  target.dispatchEvent(
    new CustomEvent("selection:change", {
      bubbles: true,
      detail: "native",
    }),
  );

  assertEquals(seen, [
    { action: "activate", arg: undefined, hasDetail: true },
    { action: "changed", arg: 0, hasDetail: true },
    { action: "changed", arg: { id: 7 }, hasDetail: true },
    { action: "changed", arg: "native", hasDetail: true },
  ]);
  assertEquals(mounted.getState().count, 4);
  mounted.destroy();
});

test.each<{ readonly name: string; readonly path: MountPath }>([
  { name: "mountTsxComponent path", path: "component" },
  { name: "generated island module path", path: "island module" },
])("$name keeps cleanups from re-entrant updated hooks", ({ path }) => {
  const cleanups: string[] = [];
  const dispatchers: Array<(action: string, arg?: unknown) => void> = [];
  const component: TsxComponent<Record<string, never>, { count: number }> = {
    name: "reentrant-cleanup",
    state: { initial: { count: 0 }, variants: [{ count: 0 }] },
    transitions: {
      outer: ({ state }) => ({ count: state.count + 1 }),
      inner: ({ state }) => ({ count: state.count + 10 }),
    },
    lifecycle: {
      mount: ({ dispatch }) => {
        dispatchers.push(dispatch);
      },
      updated: ({ state, previousState, dispatch }) => {
        if (previousState.count === 0) {
          dispatch("inner");
          return () => cleanups.push(`outer:${state.count}`);
        }

        return () => cleanups.push(`inner:${state.count}`);
      },
    },
    render: ({ state }) => h("p", {}, String(state.count)),
  };
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const mounted = mountPath(path, component, doc, root, {});
  const dispatch = dispatchers[0];

  if (!dispatch) {
    throw new Error("mount hook did not receive dispatch");
  }

  dispatch("outer");
  assertEquals(mounted.getState().count, 11);
  assertEquals(cleanups, []);

  dispatch("inner");
  assertEquals(mounted.getState().count, 21);
  assertEquals(cleanups.slice().sort(), ["inner:11", "outer:1"]);

  mounted.destroy();
  assertEquals(cleanups.slice().sort(), ["inner:11", "inner:21", "outer:1"]);
});

test("generated island module path does not double-dispatch salt-reserved declared events", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const component: TsxComponent<Record<string, never>, { count: number }> = {
    name: "salt-overlap",
    state: { initial: { count: 0 }, variants: [{ count: 0 }] },
    events: { click: "bump" },
    transitions: {
      bump: ({ state }) => ({ count: state.count + 1 }),
    },
    render: ({ state }) =>
      h(
        "button",
        { class: "target", salt: { click: "bump" } },
        String(state.count),
      ),
  };
  const listeners = componentEventListeners(component);

  assertEquals(
    (listeners as Array<Extract<Listen<ActionMessage>, { tag: "on" }>>).map(
      (listener) => listener.event,
    ),
    [],
  );
  const mounted = mountPath("island module", component, doc, root, {});
  const target = root.querySelector(".target") as unknown as MockElement;
  target.dispatchEvent(new MockEvent("click", { bubbles: true }));

  assertEquals(mounted.getState().count, 0);
  mounted.destroy();
});

test("mountTsxComponent path does not double-dispatch salt-reserved declared events", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const component: TsxComponent<Record<string, never>, { count: number }> = {
    name: "salt-overlap",
    state: { initial: { count: 0 }, variants: [{ count: 0 }] },
    events: { click: "bump" },
    transitions: {
      bump: ({ state }) => ({ count: state.count + 1 }),
    },
    render: ({ state }) =>
      h(
        "button",
        { class: "target", salt: { click: "bump" } },
        String(state.count),
      ),
  };
  const mounted = mountPath("component", component, doc, root, {});
  const target = root.querySelector(".target") as unknown as MockElement;
  target.dispatchEvent(new MockEvent("click", { bubbles: true }));

  assertEquals(mounted.getState().count, 1);
  mounted.destroy();
});

test("componentEventListeners ignores salt-reserved event names", () => {
  const listeners = componentEventListeners({
    events: {
      click: "clicked",
      input: "input",
      change: "change",
      keydown: "keydown",
      submit: "submit",
      dragstart: "start",
    },
  } as unknown as Partial<
    Pick<TsxComponent<Record<string, never>, Record<string, never>>, "events">
  >);
  type OnListener = Extract<Listen<ActionMessage>, { tag: "on" }>;

  assertEquals(
    listeners.map((listener) => (listener as OnListener).event),
    ["dragstart"],
  );
});

test("componentEventListeners normalizes valid declarations and ignores bad ones", () => {
  const listeners = componentEventListeners({
    events: {
      drop: "drop",
      dragstart: { action: "start", selector: ".row" },
      scroll: { action: "scroll", selector: ".list" },
      empty: "",
      blankSelector: { action: "ok", selector: "" },
      nonStringSelector: { action: "ok", selector: 1 },
      badAction: { action: "" },
      nonStringAction: { action: 1 },
      nonObject: 4,
      nullValue: null,
      arrayValue: [],
    },
  } as unknown as Partial<
    Pick<TsxComponent<Record<string, never>, Record<string, never>>, "events">
  >);
  type OnListener = Extract<Listen<ActionMessage>, { tag: "on" }>;

  assertEquals(
    listeners.map((listener) => ({
      tag: listener.tag,
      event: (listener as OnListener).event,
      selector: (listener as OnListener).selector,
      closest: (listener as OnListener).closest,
      capture: (listener as OnListener).capture,
    })),
    [
      {
        tag: "on",
        event: "dragstart",
        selector: ".row",
        closest: true,
        capture: true,
      },
      {
        tag: "on",
        event: "drop",
        selector: undefined,
        closest: true,
        capture: true,
      },
      {
        tag: "on",
        event: "scroll",
        selector: ".list",
        closest: true,
        capture: true,
      },
    ],
  );
  assertEquals(
    componentEventListeners({
      events: [] as unknown as Record<string, string>,
    }),
    [],
  );
  assertEquals(componentEventListeners({}), []);
});

test("declared events ignore malformed selectors without throwing", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const component: TsxComponent<
    Record<string, never>,
    { readonly count: number }
  > = {
    name: "bad-selector",
    state: { initial: { count: 0 }, variants: [{ count: 0 }] },
    events: { activate: { action: "bump", selector: "[" } },
    transitions: {
      bump: ({ state }) => ({ count: state.count + 1 }),
    },
    render: ({ state }) =>
      h("button", { class: "target" }, String(state.count)),
  };
  const mounted = mountTsxComponent(
    component,
    asElement(root),
    {},
    {
      doc: asDoc(doc),
    },
  );
  const target = root.querySelector(".target") as unknown as MockElement;
  target.closest = () => {
    throw new Error("invalid selector");
  };
  target.dispatchEvent(new MockEvent("activate", { bubbles: true }));
  assertEquals(mounted.getState().count, 0);
  mounted.destroy();

  const module = generatedModule(component);
  const root2 = doc.createElement("div");
  doc.body.appendChild(root2);
  createIsland(module, asElement(root2), {}, asDoc(doc));
  const target2 = root2.querySelector(".target") as unknown as MockElement;
  target2.closest = () => {
    throw new Error("invalid selector");
  };
  target2.dispatchEvent(new MockEvent("activate", { bubbles: true }));
  assertEquals(target2.textContent, "0");
});

test("updated hook can restore focus and scroll after a keyed fragment swap", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  type ItemState = {
    readonly items: readonly string[];
    readonly selected: string;
  };
  const scrollCalls: Array<{ block?: string }> = [];
  const focusLog: string[] = [];
  const component: TsxComponent<Record<string, never>, ItemState> = {
    name: "focus-list",
    state: {
      initial: { items: ["a", "b"], selected: "a" },
      variants: [{ items: ["a", "b"], selected: "a" }],
    },
    events: {
      "selection:change": { selector: ".row", action: "select" },
    },
    transitions: {
      select: ({ state, arg }) => ({
        items: [...state.items].reverse(),
        selected: typeof arg === "string" ? arg : state.selected,
      }),
    },
    lifecycle: {
      updated: ({ root: islandRoot, state, previousState }) => {
        if (state.selected === previousState.selected) {
          return;
        }

        const target = islandRoot.querySelector(
          `[data-id="${state.selected}"] button`,
        ) as unknown as MockElement & {
          scrollIntoView?: (options: { block?: string }) => void;
        };

        focusLog.push(`focus:${state.selected}`);
        target.focus();
        target.scrollIntoView?.({ block: "center" });
      },
    },
    render: ({ state }) =>
      fragment(
        ...state.items.map((id) =>
          h(
            "div",
            { key: id, class: "row", "data-id": id },
            h("button", { class: "pick" }, id),
          ),
        ),
      ),
  };
  const mounted = mountPath("component", component, doc, root, {});
  const second = root.querySelector('[data-id="b"]') as unknown as MockElement;
  const secondButton = second.querySelector("button") as unknown as MockElement;

  secondButton.focus();
  assertEquals(doc.activeElement === secondButton, true);

  const targetButton = root.querySelector(
    '[data-id="b"] button',
  ) as unknown as MockElement & {
    scrollIntoView?: (options: { block?: string }) => void;
  };

  targetButton.scrollIntoView = (options) => scrollCalls.push(options);
  second.dispatchEvent(
    new MockCustomEvent("selection:change", {
      bubbles: true,
      detail: "b",
    }),
  );

  assertEquals(mounted.getState().selected, "b");
  assertEquals(focusLog, ["focus:b"]);
  assertEquals(doc.activeElement === targetButton, true);
  assertEquals(scrollCalls, [{ block: "center" }]);
  mounted.destroy();
});
