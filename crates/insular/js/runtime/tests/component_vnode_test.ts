/**
 * Tests for component VNodes: mount, patch, destroy, keys and hydration.
 *
 * @module
 */

import { AssertionError, assert, assertEquals, assertSame } from "./assert.ts";
import { autoMountTsxIslands, mountTsxComponent } from "../src/component.ts";
import type { TsxComponent } from "../src/component.ts";
import { create, patch } from "../src/diffpatch.ts";
import { createIsland, none, on } from "../src/island.ts";
import type { IslandModule } from "../src/island.ts";
import type { ComponentDescriptor } from "../src/vdom.ts";
import { fragment, h, normalizeClass } from "../src/vdom.ts";
import { MockDocument, MockElement, MockEvent } from "./dom-mock.ts";

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asElement(el: unknown): Element {
  return el as Element;
}

function asNode(el: MockElement): Node {
  return el as unknown as Node;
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

type LabelProps = { readonly label: string };
type CountState = { readonly count: number };

interface BadgeComponent extends TsxComponent<LabelProps, CountState> {
  readonly renders: () => number;
}

function badgeComponent(): BadgeComponent {
  let renders = 0;
  const component: TsxComponent<LabelProps, CountState> = {
    name: "badge",
    state: {
      initial: { count: 2 },
      variants: [{ count: 2 }],
    },
    transitions: {},
    render: ({ props, state }) => {
      renders += 1;

      return h(
        "span",
        {
          class: "badge base",
          style: "color:blue",
          "aria-label": "inner",
        },
        `${props.label}:${state.count}`,
      );
    },
  };

  return Object.assign(component, { renders: () => renders });
}

test("h creates a normalized component VNode for a descriptor", () => {
  const badge = badgeComponent();
  const child = h("i", {}, "nested");
  const node = h(
    badge,
    { label: "Hi", class: ["extra", false, "hot"], key: "b1" },
    child,
    "tail",
  );

  assertEquals(node.kind, "component");
  assertEquals(node.component, badge);
  assertEquals(node.key, "b1");
  assertEquals(node.props.label, "Hi");
  assertEquals(node.props.class, "extra hot");
  assertEquals(node.children.length, 2);
  assertEquals(node.children[0], child);

  if (node.children[1]?.kind !== "text") {
    throw new AssertionError("expected text child");
  }

  assertEquals(node.children[1].value, "tail");
});

test("create mounts a component with stamp, state and forwarded attributes", () => {
  const doc = new MockDocument();
  const badge = badgeComponent();
  const node = h(badge, {
    label: "Hi",
    class: ["extra", false, "hot"],
    id: "x",
    style: "color:red",
    "data-kind": "a",
    "aria-label": "outer",
    ignored: "own",
  });
  const element = required(create(node, asDoc(doc))) as unknown as MockElement;

  assertEquals(element.tagName, "SPAN");
  assertEquals(element.textContent, "Hi:2");
  assertEquals(
    element.getAttribute("class"),
    normalizeClass(["badge base", "extra hot"]),
  );
  assertEquals(element.getAttribute("style"), "color:blue; color:red");
  assertEquals(element.getAttribute("id"), "x");
  assertEquals(element.getAttribute("data-kind"), "a");
  assertEquals(element.getAttribute("aria-label"), "outer");
  assertEquals(element.getAttribute("data-insular-component"), "badge");
  assertEquals(badge.renders(), 1);
});

test("create applies omitted and bare forwarded attributes like the server", () => {
  const doc = new MockDocument();
  const badge = badgeComponent();
  const removed = required(
    create(h(badge, { label: "A", class: false, style: null }), asDoc(doc)),
  ) as unknown as MockElement;

  assertEquals(removed.getAttribute("class"), null);
  assertEquals(removed.getAttribute("style"), null);

  const bare = required(
    create(h(badge, { label: "B", id: true, "data-open": true }), asDoc(doc)),
  ) as unknown as MockElement;

  assertEquals(bare.getAttribute("id"), "");
  assertEquals(bare.getAttribute("data-open"), "");
});

test("component render can return a fragment or nested component root", () => {
  const doc = new MockDocument();
  const badge = badgeComponent();
  const wrapper: TsxComponent<LabelProps, null> = {
    name: "wrapper",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => fragment(h("b", {}, props.label), h(badge, props)),
  };
  const host = required(
    create(h("div", {}, [h(wrapper, { label: "Hi" })]), asDoc(doc)),
  ) as unknown as MockElement;

  assertEquals(host.children.length, 2);
  assertEquals(host.children[0].tagName, "B");
  assertEquals(host.children[0].textContent, "Hi");
  assertEquals(
    host.children[0].getAttribute("data-insular-component"),
    "wrapper",
  );
  assertEquals(host.children[1].tagName, "SPAN");
  assertEquals(host.children[1].textContent, "Hi:2");
  assertEquals(
    host.children[1].getAttribute("data-insular-component"),
    "wrapper",
  );
  assertEquals(host.children[1].getAttribute("class"), "badge base");
});

test("patch updates child props in place and reuses the child DOM node", () => {
  const doc = new MockDocument();
  const badge = badgeComponent();
  const parent = doc.createElement("div");
  doc.body.appendChild(parent);
  const first = h("div", {}, [h(badge, { label: "A" })]);
  const node = required(create(first, asDoc(doc))) as unknown as MockElement;
  parent.appendChild(node);
  const childNode = node.childNodes[0];
  const second = h("div", {}, [h(badge, { label: "B", class: "highlight" })]);

  patch(asNode(node), second, first, asDoc(doc));

  assertEquals(node.childNodes.length, 1);
  assertSame(node.childNodes[0], childNode);
  assertEquals(node.childNodes[0].textContent, "B:2");
  assertEquals(
    (node.childNodes[0] as unknown as MockElement).getAttribute("class"),
    "badge base highlight",
  );
  assertEquals(badge.renders(), 2);
});

test("patch removes a component and destroys its subtree", () => {
  const doc = new MockDocument();
  const badge = badgeComponent();
  const parent = doc.createElement("div");
  doc.body.appendChild(parent);
  const first = h("div", {}, [h(badge, { label: "A" })]);
  const node = required(create(first, asDoc(doc))) as unknown as MockElement;
  parent.appendChild(node);
  const child = node.childNodes[0];
  const second = h("div", {}, []);

  patch(asNode(node), second, first, asDoc(doc));

  assertEquals(node.childNodes.length, 0);
  assertEquals(child.parentNode, null);
});

test("patch replaces a component when the descriptor or key changes", () => {
  const doc = new MockDocument();
  const badge = badgeComponent();
  const other: TsxComponent<LabelProps, null> = {
    name: "other",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h("em", {}, props.label),
  };
  const parent = doc.createElement("div");
  doc.body.appendChild(parent);
  const first = h("div", {}, [h(badge, { label: "A" })]);
  const node = required(create(first, asDoc(doc))) as unknown as MockElement;
  parent.appendChild(node);
  const oldChild = node.childNodes[0];
  const second = h("div", {}, [h(other, { label: "A" })]);
  patch(asNode(node), second, first, asDoc(doc));

  assertEquals(oldChild.parentNode, null);
  assertEquals(node.childNodes[0].nodeName, "EM");
  assertEquals(node.childNodes[0].textContent, "A");

  const third = h("div", {}, [h(other, { label: "A", key: "next" })]);
  patch(asNode(node), third, second, asDoc(doc));
  assertEquals(node.childNodes[0].nodeName, "EM");

  const keyedFirst = h("div", {}, [h(badge, { label: "K", key: "a" })]);
  const keyedNode = required(
    create(keyedFirst, asDoc(doc)),
  ) as unknown as MockElement;
  parent.appendChild(keyedNode);
  const oldKeyed = keyedNode.childNodes[0];
  const keyedSecond = h("div", {}, [h(badge, { label: "K", key: "b" })]);
  patch(asNode(keyedNode), keyedSecond, keyedFirst, asDoc(doc));
  assert(oldKeyed !== keyedNode.childNodes[0]);
});

test("keyed child components keep DOM nodes when reordered", () => {
  const doc = new MockDocument();
  const item: TsxComponent<LabelProps, null> = {
    name: "item",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h("li", {}, props.label),
  };
  const parent = doc.createElement("div");
  doc.body.appendChild(parent);
  const first = h("ul", {}, [
    h(item, { key: "a", label: "A" }),
    h(item, { key: "b", label: "B" }),
  ]);
  const list = required(create(first, asDoc(doc))) as unknown as MockElement;
  parent.appendChild(list);
  const nodeA = list.childNodes[0];
  const nodeB = list.childNodes[1];
  const second = h("ul", {}, [
    h(item, { key: "b", label: "B2" }),
    h(item, { key: "a", label: "A2" }),
  ]);

  patch(asNode(list), second, first, asDoc(doc));

  assertEquals(list.childNodes.length, 2);
  assertSame(list.childNodes[0], nodeB);
  assertSame(list.childNodes[1], nodeA);
  assertEquals(list.textContent, "B2A2");
});

test("component VNodes mount through fragments with nested children", () => {
  const doc = new MockDocument();
  const leaf: TsxComponent<LabelProps, null> = {
    name: "leaf",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h("i", {}, props.label),
  };
  const group: TsxComponent<LabelProps, null> = {
    name: "group",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) =>
      h("p", {}, [h(leaf, { label: props.label }), " tail"]),
  };
  const view = fragment(
    h(group, { label: "A" }),
    fragment(h(leaf, { label: "B" })),
  );
  const node = required(
    create(h("div", {}, [view]), asDoc(doc)),
  ) as unknown as MockElement;

  assertEquals(node.textContent, "A tailB");
  assertEquals(
    node.children[0].getAttribute("data-insular-component"),
    "group",
  );
  assertEquals(
    node.children[0].children[0].getAttribute("data-insular-component"),
    "leaf",
  );
  assertEquals(node.children[1].getAttribute("data-insular-component"), "leaf");
});

test("child event updates parent state and child props", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const child: TsxComponent<LabelProps, null> = {
    name: "child",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) =>
      h("button", { type: "button", salt: { click: "poke" } }, props.label),
  };
  const parent: TsxComponent<Record<string, never>, { count: number }> = {
    name: "parent",
    state: { initial: { count: 0 }, variants: [{ count: 0 }] },
    transitions: {
      poke: ({ state }) => ({ count: state.count + 1 }),
    },
    render: ({ state }) =>
      h("div", {}, [h(child, { label: `Count ${state.count}` })]),
  };
  const mounted = mountTsxComponent(
    parent,
    asElement(root),
    {},
    {
      doc: asDoc(doc),
    },
  );
  const firstButton = required(findElement(root, "button"), "button");

  firstButton.dispatchEvent(new MockEvent("click", { bubbles: true }));

  assertEquals(mounted.getState().count, 1);
  assertEquals(root.textContent, "Count 1");
  assertEquals(root.childNodes.length, 1);
  assertSame(
    root.childNodes[0].childNodes[0],
    firstButton as unknown as MockElement,
  );
  mounted.destroy();
  assertEquals(root.childNodes.length, 0);
});

test("createIsland hydrates child components in place and patches them", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  root.setAttribute("data-insular-component", "host");
  root.setAttribute("data-insular-island", "host");
  const child: TsxComponent<LabelProps, null> = {
    name: "child",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h("span", { class: "child" }, props.label),
  };
  const serverChild = required(
    create(h(child, { label: "A" }), asDoc(doc)),
  ) as unknown as MockElement;
  root.appendChild(serverChild);
  doc.body.appendChild(root);

  type Msg = { readonly type: "next" };
  const module: IslandModule<Record<string, never>, { label: string }, Msg> = {
    init: () => [{ label: "A" }, none()],
    update: (_msg, model) => [{ label: `${model.label}!` }, none()],
    view: (model) =>
      h("div", { class: "host" }, [h(child, { label: model.label })]),
    listen: () => [on("click", (): Msg => ({ type: "next" }))],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  assertEquals(root.childNodes.length, 1);
  assertSame(root.childNodes[0], serverChild);
  assertEquals(root.textContent, "A");

  root.dispatchEvent(new MockEvent("click", { bubbles: true }));

  assertEquals(root.childNodes.length, 1);
  assertSame(root.childNodes[0], serverChild);
  assertEquals(root.textContent, "A!");
});

test("mountTsxComponent hydration matches component markup and keeps nodes", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const child: TsxComponent<LabelProps, null> = {
    name: "child",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h("span", { class: "child" }, props.label),
  };
  const parent: TsxComponent<LabelProps, null> = {
    name: "parent",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h("div", {}, [h(child, props)]),
  };
  const server = required(
    create(h("div", {}, [h(child, { label: "A" })]), asDoc(doc)),
  ) as unknown as MockElement;
  root.appendChild(server);
  const serverChild = server.childNodes[0];
  const mismatches: unknown[] = [];
  root.addEventListener("insular:hydration-mismatch", (event) => {
    mismatches.push((event as CustomEvent).detail);
  });

  const mounted = mountTsxComponent(
    parent,
    asElement(root),
    { label: "A" },
    {
      doc: asDoc(doc),
      hydrate: true,
    },
  );

  assertEquals(mismatches.length, 0);
  assertSame(root.childNodes[0], server);
  assertSame(server.childNodes[0], serverChild);
  mounted.destroy();
});

test("autoMountTsxIslands skips component roots nested inside another root", () => {
  const doc = new MockDocument();
  const parent = doc.createElement("div");
  parent.setAttribute("data-insular-component", "host");
  parent.setAttribute("data-props", '{"label":"outer"}');
  const nested = doc.createElement("span");
  nested.setAttribute("data-insular-component", "host");
  nested.setAttribute("data-props", '{"label":"inner"}');
  parent.appendChild(nested);
  doc.body.appendChild(parent);
  const component: TsxComponent<LabelProps, null> = {
    name: "host",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h("p", {}, props.label),
  };

  const result = autoMountTsxIslands({ host: component }, { doc: asDoc(doc) });

  assertEquals(result.mounted.length, 1);
  assertEquals(parent.textContent, "outer");
  result.destroy();
});

test("createIsland skips server whitespace trivia while patching children", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  root.setAttribute("data-insular-component", "host");
  root.setAttribute("data-insular-island", "host");
  const child: TsxComponent<LabelProps, null> = {
    name: "child",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h("p", { class: "child" }, props.label),
  };
  const serverChild = required(
    create(h(child, { label: "A" }), asDoc(doc)),
  ) as unknown as MockElement;
  root.appendChild(serverChild);
  root.appendChild(doc.createTextNode("\n"));
  const serverTail = doc.createElement("span");
  serverTail.textContent = "tail";
  root.appendChild(serverTail);
  doc.body.appendChild(root);

  type Msg = { readonly type: "next" };
  const module: IslandModule<
    Record<string, never>,
    { label: string; tail: string },
    Msg
  > = {
    init: () => [{ label: "A", tail: "tail" }, none()],
    update: (_msg, model) => [
      { label: `${model.label}!`, tail: `${model.tail}!` },
      none(),
    ],
    view: (model) =>
      h("div", { class: "host" }, [
        h(child, { label: model.label }),
        h("span", {}, model.tail),
      ]),
    listen: () => [on("click", (): Msg => ({ type: "next" }))],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));
  assertEquals(root.childNodes.length, 3);
  root.dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(root.childNodes.length, 2);
  assertSame(root.childNodes[0], serverChild);
  assertSame(root.childNodes[1], serverTail);
  assertEquals(root.textContent, "A!tail!");
});

test("autoMountTsxIslands mounts a wrapper-free marker range as one component", () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const before = doc.createElement("em");
  before.textContent = "before";
  const start = doc.createComment("insular-island");
  const first = doc.createElement("p");
  first.setAttribute("data-insular-component", "pairs");
  first.setAttribute("data-insular-island", "pairs");
  first.setAttribute("data-insular-props", '{"label":"A"}');
  first.textContent = "A";
  const second = doc.createElement("span");
  second.setAttribute("data-insular-component", "pairs");
  second.setAttribute("data-insular-island", "pairs");
  second.setAttribute("data-insular-props", '{"label":"A"}');
  second.textContent = "A";
  const end = doc.createComment("/insular-island");
  const after = doc.createElement("strong");
  after.textContent = "after";

  for (const node of [before, start, first, second, end, after]) {
    container.appendChild(node);
  }

  doc.body.appendChild(container);

  const component: TsxComponent<{ readonly label: string }, null> = {
    name: "pairs",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) =>
      fragment(h("p", {}, props.label), h("span", {}, props.label)),
  };

  const result = autoMountTsxIslands(
    { pairs: component },
    { doc: asDoc(doc), hydrate: true },
  );

  assertEquals(result.mounted.length, 1);
  assertEquals(container.childNodes.length, 6);
  assertSame(container.childNodes[2], first);
  assertSame(container.childNodes[3], second);

  result.mounted[0].render();
  assertEquals(container.childNodes.length, 6);
  assertSame(container.childNodes[2], first);
  assertEquals(first.textContent, "A");
  assertEquals(second.textContent, "A");

  result.destroy();
  assertEquals(container.childNodes.length, 4);
  assertSame(container.childNodes[0], before);
  assertSame(container.childNodes[1], start);
  assertSame(container.childNodes[2], end);
  assertSame(container.childNodes[3], after);
});

test("autoMountTsxIslands logs malformed props for a marker range and skips it", () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const start = doc.createComment("insular-island");
  const first = doc.createElement("p");
  first.setAttribute("data-insular-component", "pairs");
  first.setAttribute("data-insular-island", "pairs");
  first.setAttribute("data-insular-props", "{");
  first.textContent = "A";
  const end = doc.createComment("/insular-island");

  for (const node of [start, first, end]) {
    container.appendChild(node);
  }

  doc.body.appendChild(container);
  const component: TsxComponent<{ readonly label: string }, null> = {
    name: "pairs",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h("p", {}, props.label),
  };
  const errors: string[] = [];
  const original = console.error;

  console.error = (...args: unknown[]) => {
    errors.push(args.map(String).join(" "));
  };

  let result: ReturnType<typeof autoMountTsxIslands> | null = null;

  try {
    result = autoMountTsxIslands(
      { pairs: component },
      { doc: asDoc(doc), hydrate: true },
    );
  } finally {
    console.error = original;
  }

  if (!result) {
    throw new AssertionError("autoMountTsxIslands did not run");
  }

  assertEquals(result.mounted.length, 0);
  assertEquals(errors.length, 1);
  assert(
    errors[0].startsWith('insular: invalid props for island "pairs": '),
    errors[0],
  );
  assertEquals(container.childNodes.length, 3);
  assertEquals(first.textContent, "A");
});

test("autoMountTsxIslands ignores unstamped elements inside marker ranges", () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  const start = doc.createComment("insular-island");
  const unstamped = doc.createElement("em");
  unstamped.textContent = "plain";
  const first = doc.createElement("p");
  first.setAttribute("data-insular-component", "pairs");
  first.setAttribute("data-insular-island", "pairs");
  first.setAttribute("data-insular-props", '{"label":"A"}');
  first.textContent = "A";
  const end = doc.createComment("/insular-island");

  for (const node of [start, unstamped, first, end]) {
    container.appendChild(node);
  }

  doc.body.appendChild(container);

  const component: TsxComponent<{ readonly label: string }, null> = {
    name: "pairs",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => fragment(h("p", {}, props.label)),
  };

  const result = autoMountTsxIslands(
    { pairs: component },
    { doc: asDoc(doc), hydrate: true },
  );

  assertEquals(result.mounted.length, 1);
  assertEquals(container.childNodes.length, 4);
  assertSame(container.childNodes[2], first);
  assertEquals(first.textContent, "A");
  result.destroy();
  assertEquals(container.childNodes.length, 2);
});

test("distinct component descriptors sharing a name replace each other", () => {
  const doc = new MockDocument();
  const parent = doc.createElement("div");
  doc.body.appendChild(parent);
  let firstRenders = 0;
  let secondRenders = 0;
  const first: TsxComponent<LabelProps, CountState> = {
    name: "twin",
    state: { initial: { count: 1 }, variants: [{ count: 1 }] },
    transitions: {},
    render: ({ props, state }) => {
      firstRenders += 1;

      return h("span", { class: "first" }, `${props.label}:${state.count}`);
    },
  };
  const second: TsxComponent<LabelProps, CountState> = {
    name: "twin",
    state: { initial: { count: 9 }, variants: [{ count: 9 }] },
    transitions: {},
    render: ({ props, state }) => {
      secondRenders += 1;

      return h("em", { class: "second" }, `${props.label}:${state.count}`);
    },
  };
  const firstVNode = h("div", {}, [h(first, { label: "A" })]);
  const node = required(
    create(firstVNode, asDoc(doc)),
  ) as unknown as MockElement;
  parent.appendChild(node);
  const oldChild = node.childNodes[0];
  const secondVNode = h("div", {}, [h(second, { label: "A" })]);

  patch(asNode(node), secondVNode, firstVNode, asDoc(doc));

  assertEquals(oldChild.parentNode, null);
  assertEquals(node.childNodes.length, 1);
  assertEquals(node.childNodes[0].nodeName, "EM");
  assertEquals(node.childNodes[0].textContent, "A:9");
  assertEquals(firstRenders, 1);
  assertEquals(secondRenders, 1);

  const updatedSecond = h("div", {}, [h(second, { label: "B" })]);
  patch(asNode(node), updatedSecond, secondVNode, asDoc(doc));

  assertEquals(node.childNodes[0].textContent, "B:9");
  assertEquals(secondRenders, 2);
});

type StateSeededProps = Readonly<Record<string, unknown>>;

function stateProbeComponent(
  name: string,
  stateSpec:
    | { readonly initial: unknown; readonly variants: readonly unknown[] }
    | undefined,
): ComponentDescriptor<StateSeededProps, unknown> {
  return {
    name,
    ...(stateSpec ? { state: stateSpec } : {}),
    transitions: {},
    render: ({ props, state }) =>
      h(
        "span",
        {},
        `${String(props.label)}:${JSON.stringify(state)}:${JSON.stringify(props.state)}`,
      ),
  };
}

test.each<{
  readonly name: string;
  readonly stateSpec:
    | { readonly initial: unknown; readonly variants: readonly unknown[] }
    | undefined;
  readonly props: StateSeededProps;
  readonly expected: string;
}>([
  {
    name: "stateful component falls back to state.initial",
    stateSpec: { initial: { count: 2 }, variants: [{ count: 2 }] },
    props: { label: "A" },
    expected: 'A:{"count":2}:undefined',
  },
  {
    name: "stateful component seeds explicit state and strips the prop",
    stateSpec: { initial: { count: 2 }, variants: [{ count: 2 }] },
    props: { label: "A", state: { count: 7 } },
    expected: 'A:{"count":7}:undefined',
  },
  {
    name: "stateful component preserves an explicit null state",
    stateSpec: { initial: { count: 2 }, variants: [{ count: 2 }] },
    props: { label: "A", state: null },
    expected: "A:null:undefined",
  },
  {
    name: "stateful component treats undefined state as absent",
    stateSpec: { initial: { count: 2 }, variants: [{ count: 2 }] },
    props: { label: "A", state: undefined },
    expected: 'A:{"count":2}:undefined',
  },
  {
    name: "stateless component keeps state as a user template prop",
    stateSpec: undefined,
    props: { label: "A", state: { kind: "active" } },
    expected: 'A:null:{"kind":"active"}',
  },
  {
    name: "stateless component omits absent state from both state and props",
    stateSpec: undefined,
    props: { label: "A" },
    expected: "A:null:undefined",
  },
])("$name", ({ stateSpec, props, expected }) => {
  const doc = new MockDocument();
  const component = stateProbeComponent("probe", stateSpec);
  const element = required(
    create(h(component, props), asDoc(doc)),
  ) as unknown as MockElement;

  assertEquals(element.textContent, expected);
});

test("component state is instance-owned after mount and ignores state prop updates", () => {
  const doc = new MockDocument();
  const parent = doc.createElement("div");
  doc.body.appendChild(parent);
  const component = stateProbeComponent("owned", {
    initial: { count: 1 },
    variants: [{ count: 1 }],
  });
  const first = h("div", {}, [
    h(component, { label: "A", state: { count: 5 } }),
  ]);
  const node = required(create(first, asDoc(doc))) as unknown as MockElement;
  parent.appendChild(node);
  const childNode = node.childNodes[0];

  assertEquals(node.textContent, 'A:{"count":5}:undefined');

  const second = h("div", {}, [
    h(component, { label: "B", state: { count: 9 } }),
  ]);
  patch(asNode(node), second, first, asDoc(doc));

  assertSame(node.childNodes[0], childNode);
  assertEquals(node.textContent, 'B:{"count":5}:undefined');

  const third = h("div", {}, [h(component, { label: "C" })]);
  patch(asNode(node), third, second, asDoc(doc));

  assertSame(node.childNodes[0], childNode);
  assertEquals(node.textContent, 'C:{"count":5}:undefined');
});

test("component roots forward attributes recursively to the rendered root", () => {
  const doc = new MockDocument();
  const leaf: TsxComponent<LabelProps, null> = {
    name: "leaf",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) =>
      h("span", { class: "leaf base", style: "color:blue" }, props.label),
  };
  const middle: TsxComponent<LabelProps, null> = {
    name: "middle",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h(leaf, props),
  };
  const wrapper: TsxComponent<LabelProps, null> = {
    name: "wrapper",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h(middle, { label: props.label }),
  };
  const forwarded = {
    label: "Hi",
    class: ["extra", false, "hot"],
    id: "x",
    style: "color:red",
    "data-kind": "a",
    "aria-label": "outer",
    ignored: "own",
  };
  const first = h("div", {}, [h(wrapper, forwarded)]);
  const node = required(create(first, asDoc(doc))) as unknown as MockElement;
  const span = node.children[0];
  const spanNode = node.childNodes[0];

  assertEquals(span.tagName, "SPAN");
  assertEquals(span.textContent, "Hi");
  assertEquals(
    span.getAttribute("class"),
    normalizeClass(["leaf base", "extra hot"]),
  );
  assertEquals(span.getAttribute("style"), "color:blue; color:red");
  assertEquals(span.getAttribute("id"), "x");
  assertEquals(span.getAttribute("data-kind"), "a");
  assertEquals(span.getAttribute("aria-label"), "outer");
  assertEquals(span.getAttribute("data-insular-component"), "wrapper");
  assertEquals(span.getAttribute("ignored"), null);

  const second = h("div", {}, [
    h(wrapper, { label: "Bye", class: "next", style: "color:green" }),
  ]);
  patch(asNode(node), second, first, asDoc(doc));

  assertSame(node.childNodes[0], spanNode);
  assertEquals(span.textContent, "Bye");
  assertEquals(span.getAttribute("class"), "leaf base next");
  assertEquals(span.getAttribute("style"), "color:blue; color:green");
  assertEquals(span.getAttribute("data-insular-component"), "wrapper");
});

test("component root recursion preserves forwarded omission and fragment roots", () => {
  const doc = new MockDocument();
  const leaf: TsxComponent<LabelProps, null> = {
    name: "leaf",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) =>
      h("span", { class: "base", style: "color:blue" }, props.label),
  };
  const wrapper: TsxComponent<LabelProps, null> = {
    name: "wrapper",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) => h(leaf, { label: props.label }),
  };
  const direct = required(
    create(h(wrapper, { label: "A", class: false, style: null }), asDoc(doc)),
  ) as unknown as MockElement;

  assertEquals(direct.getAttribute("class"), null);
  assertEquals(direct.getAttribute("style"), null);
  assertEquals(direct.getAttribute("data-insular-component"), "wrapper");

  const fragments: TsxComponent<LabelProps, null> = {
    name: "fragments",
    state: { initial: null, variants: [null] },
    transitions: {},
    render: ({ props }) =>
      fragment(h("b", {}, props.label), h(leaf, { label: props.label })),
  };
  const group = required(
    create(
      h("div", {}, [h(fragments, { label: "B", id: "root" })]),
      asDoc(doc),
    ),
  ) as unknown as MockElement;

  assertEquals(group.children.length, 2);
  assertEquals(group.children[0].getAttribute("id"), "root");
  assertEquals(
    group.children[0].getAttribute("data-insular-component"),
    "fragments",
  );
  assertEquals(group.children[1].getAttribute("id"), "root");
  assertEquals(
    group.children[1].getAttribute("data-insular-component"),
    "fragments",
  );
});
