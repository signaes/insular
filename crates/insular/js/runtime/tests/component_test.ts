/**
 * Tests for the TSX island component runtime.
 *
 * @module
 */

import { assertSame, assertEquals } from "./assert.ts";
import {
  autoMountTsxIslands,
  hydrationMismatch,
  mountTsxComponent,
  seedIslandState,
} from "../src/component.ts";
import type { TsxComponent } from "../src/component.ts";
import { create } from "../src/diffpatch.ts";
import { MockDocument, MockElement, MockEvent } from "./dom-mock.ts";
import { emitEvent } from "../src/effects.ts";
import { parseIslandProps } from "../src/island.ts";
import { fragment, h } from "../src/vdom.ts";

type Props = { label: string };
type State = { kind: "idle"; count: number };

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asElement(el: unknown): Element {
  return el as Element;
}

function makeComponent(): TsxComponent<Props, State> {
  return {
    name: "counter-card",
    state: {
      initial: { kind: "idle", count: 0 },
      variants: [{ kind: "idle", count: 0 }],
    },
    transitions: {
      increment: ({ state }) => ({ kind: "idle", count: state.count + 1 }),
      open: () => ({
        bridge: {
          target: "#panel",
          swap: "innerHTML",
          history: "push",
          url: "/panel",
        },
      }),
    },
    render: ({ props, state }) =>
      h("section", { class: ["card", state.count > 0 && "card--active"] }, [
        h("p", { class: "label" }, props.label),
        h(
          "button",
          {
            type: "button",
            salt: { click: "increment" },
            "data-focus-key": "inc",
          },
          String(state.count),
        ),
        h("button", { type: "button", salt: { click: "open" } }, "Open"),
      ]),
  };
}

test("mountTsxComponent renders, dispatches salt actions and keeps focus", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const mounted = mountTsxComponent(
    makeComponent(),
    asElement(root),
    { label: "Contador" },
    { doc: asDoc(doc) },
  );
  assertEquals(root.textContent, "Contador0Open");

  const section = root.firstChild as unknown as MockElement;
  const first = section.querySelectorAll("button")[0];
  first.focus();
  const click = new MockEvent("click", { bubbles: true });
  first.dispatchEvent(click);
  assertEquals(mounted.getState().count, 1);
  assertEquals(root.textContent, "Contador1Open");
  assertEquals(
    doc.activeElement === section.querySelectorAll("button")[0],
    true,
  );
  mounted.destroy();
  assertEquals(root.childNodes.length, 0);
});

test("bridge transitions emit insular:bridge and call onBridge", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const events: unknown[] = [];
  root.addEventListener("insular:bridge", (event) => {
    events.push((event as CustomEvent).detail);
  });
  const mounted = mountTsxComponent(
    makeComponent(),
    asElement(root),
    { label: "x" },
    { doc: asDoc(doc) },
  );
  const section = root.firstChild as unknown as MockElement;
  const open = section.querySelectorAll("button")[1];
  open.dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(events.length, 1);
  assertEquals(events[0], {
    target: "#panel",
    swap: "innerHTML",
    history: "push",
    url: "/panel",
  });

  mounted.destroy();
  const bridged: unknown[] = [];
  const mountedWithCallback = mountTsxComponent(
    makeComponent(),
    asElement(root),
    { label: "y" },
    { doc: asDoc(doc), onBridge: (command) => bridged.push(command) },
  );
  const secondSection = root.firstChild as unknown as MockElement;
  secondSection
    .querySelectorAll("button")[1]
    .dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(bridged.length, 1);
  mountedWithCallback.destroy();
});

test("hydration mismatch reports differing markup and not matching markup", () => {
  assertEquals(
    hydrationMismatch("<div>\n <p>a</p>\n</div>", "<div><p>a</p></div>"),
    null,
  );
  assertEquals(hydrationMismatch("<p>a</p>", "<p>b</p>"), {
    expected: "<p>b</p>",
    actual: "<p>a</p>",
  });

  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  root.appendChild(doc.createTextNode("wrong"));
  const mismatches: unknown[] = [];
  root.addEventListener("insular:hydration-mismatch", (event) => {
    mismatches.push((event as CustomEvent).detail);
  });
  const mounted = mountTsxComponent(
    makeComponent(),
    asElement(root),
    { label: "x" },
    { doc: asDoc(doc), hydrate: true },
  );
  assertEquals(mismatches.length, 1);
  mounted.destroy();

  const probeRoot = doc.createElement("div");
  doc.body.appendChild(probeRoot);
  const probe = mountTsxComponent(
    makeComponent(),
    asElement(probeRoot),
    { label: "x" },
    { doc: asDoc(doc) },
  );
  const serverNode = probeRoot.firstChild?.cloneNode(true);
  probe.destroy();
  const matchingRoot = doc.createElement("div");
  doc.body.appendChild(matchingRoot);
  if (serverNode) {
    matchingRoot.appendChild(serverNode);
  }
  const mismatchEvents: unknown[] = [];
  matchingRoot.addEventListener("insular:hydration-mismatch", (event) => {
    mismatchEvents.push(event);
  });
  const hydrateMounted = mountTsxComponent(
    makeComponent(),
    asElement(matchingRoot),
    { label: "x" },
    { doc: asDoc(doc), hydrate: true },
  );
  assertEquals(mismatchEvents.length, 0);
  hydrateMounted.destroy();
});

type SeedState = { kind: string; count: number };

const seedInitial: SeedState = { kind: "idle", count: 0 };
const statefulDescriptor: Partial<
  Pick<TsxComponent<unknown, SeedState>, "state">
> = {
  state: { initial: seedInitial, variants: [seedInitial] },
};
const statelessDescriptor: Partial<
  Pick<TsxComponent<unknown, SeedState>, "state">
> = {};

interface SeedCase {
  readonly name: string;
  readonly descriptor: Partial<Pick<TsxComponent<unknown, SeedState>, "state">>;
  readonly props: unknown;
  readonly expectedState: SeedState | null;
  readonly expectedProps: unknown;
}

test.each<SeedCase>([
  {
    name: "seedIslandState falls back to state.initial when state is absent",
    descriptor: statefulDescriptor,
    props: { label: "x" },
    expectedState: seedInitial,
    expectedProps: { label: "x" },
  },
  {
    name: "seedIslandState seeds explicit server state and strips the reserved key",
    descriptor: statefulDescriptor,
    props: { label: "x", state: { kind: "active", count: 2 } },
    expectedState: { kind: "active", count: 2 },
    expectedProps: { label: "x" },
  },
  {
    name: "seedIslandState preserves an explicit null state",
    descriptor: statefulDescriptor,
    props: { label: "x", state: null },
    expectedState: null,
    expectedProps: { label: "x" },
  },
  {
    name: "seedIslandState treats an undefined state as absent",
    descriptor: statefulDescriptor,
    props: { label: "x", state: undefined },
    expectedState: seedInitial,
    expectedProps: { label: "x" },
  },
  {
    name: "seedIslandState keeps a user state prop for stateless components",
    descriptor: statelessDescriptor,
    props: { label: "x", state: { kind: "active", count: 2 } },
    expectedState: null,
    expectedProps: { label: "x", state: { kind: "active", count: 2 } },
  },
  {
    name: "seedIslandState ignores non-object props",
    descriptor: statefulDescriptor,
    props: null,
    expectedState: seedInitial,
    expectedProps: null,
  },
  {
    name: "seedIslandState ignores array props",
    descriptor: statefulDescriptor,
    props: [],
    expectedState: seedInitial,
    expectedProps: [],
  },
  {
    name: "seedIslandState ignores primitive props",
    descriptor: statefulDescriptor,
    props: "props",
    expectedState: seedInitial,
    expectedProps: "props",
  },
])("$name", ({ descriptor, props, expectedState, expectedProps }) => {
  const seeded = seedIslandState<unknown, SeedState>(descriptor, props);

  assertEquals(seeded.state, expectedState);
  assertEquals(seeded.props, expectedProps);
});

test("seedIslandState ignores inherited state properties", () => {
  const props = Object.create({
    state: { kind: "active", count: 9 },
  }) as Record<string, unknown>;

  props.label = "x";
  const seeded = seedIslandState<unknown, SeedState>(statefulDescriptor, props);

  assertEquals(seeded.state, seedInitial);
  assertEquals(seeded.props, props);
});

test("mountTsxComponent hydrates seeded server state without mismatch", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const component = makeComponent();
  const serverState: State = { kind: "idle", count: 2 };
  const serverProps = { label: "x", state: serverState };
  const serverNode = create(
    component.render({ props: { label: "x" }, state: serverState }),
    asDoc(doc),
  ) as unknown as MockElement | null;

  if (serverNode) {
    root.appendChild(serverNode);
  }

  const beforeMarkup = root.innerHTML;
  const mismatches: unknown[] = [];
  root.addEventListener("insular:hydration-mismatch", (event) => {
    mismatches.push((event as CustomEvent).detail);
  });
  const mounted = mountTsxComponent(component, asElement(root), serverProps, {
    doc: asDoc(doc),
    hydrate: true,
  });

  assertEquals(mismatches.length, 0);
  assertEquals(root.innerHTML, beforeMarkup);
  assertEquals(mounted.getState(), serverState);
  const section = root.firstChild as unknown as MockElement;
  const first = section.querySelectorAll("button")[0];
  first.dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(mounted.getState().count, 3);
  mounted.destroy();
});

test("focus trap selector installs modal keyboard handling and restores on destroy", () => {
  const doc = new MockDocument();
  const outside = doc.createElement("button");
  doc.body.appendChild(outside);
  outside.focus();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const component: TsxComponent<Props, State> = {
    ...makeComponent(),
    render: ({ props }) =>
      h("div", { id: "dialog", "data-modal": "true" }, [
        h("button", { type: "button" }, "A"),
        h("input", { type: "text" }),
        h("p", {}, props.label),
      ]),
  };
  let escapes = 0;
  const mounted = mountTsxComponent(
    component,
    asElement(root),
    { label: "modal" },
    {
      doc: asDoc(doc),
      focusTrapSelector: "#dialog",
      onEscape: () => {
        escapes += 1;
      },
    },
  );
  const dialog = root.querySelector("#dialog");
  assertEquals(Boolean(dialog), true);
  assertEquals(
    doc.activeElement === dialog?.querySelectorAll("button")[0],
    true,
  );

  const event = new MockEvent("keydown", { cancelable: true }) as unknown as {
    key: string;
    shiftKey: boolean;
  };
  event.key = "Tab";
  event.shiftKey = false;
  dialog?.dispatchEvent(event as unknown as Event);
  assertEquals(
    doc.activeElement === dialog?.querySelectorAll("input")[0],
    true,
  );
  event.key = "Escape";
  dialog?.dispatchEvent(event as unknown as Event);
  assertEquals(escapes, 1);
  mounted.destroy();
  assertEquals(doc.activeElement === outside, true);
});

function captureErrors<T>(run: () => T): { errors: string[]; value: T } {
  const errors: string[] = [];
  const original = console.error;

  console.error = (...args: unknown[]) => {
    errors.push(args.map(String).join(" "));
  };

  try {
    return { errors, value: run() };
  } finally {
    console.error = original;
  }
}

function invalidPropsMessage(raw: string): string {
  const parsed = parseIslandProps(raw);

  if (parsed.ok) {
    throw new Error(`expected invalid props for ${raw}`);
  }

  return parsed.error.message;
}

test("autoMountTsxIslands mounts roots by component name with JSON props", () => {
  const doc = new MockDocument();
  const first = doc.createElement("div");
  first.setAttribute("data-insular-component", "counter-card");
  first.setAttribute("data-props", '{"label":"A"}');
  const second = doc.createElement("div");
  second.setAttribute("data-insular-component", "counter-card");
  second.setAttribute("data-props", "not json");
  const missing = doc.createElement("div");
  missing.setAttribute("data-insular-component", "unknown");
  const unnamed = doc.createElement("div");
  unnamed.setAttribute("data-insular-component", "");
  doc.body.appendChild(first);
  doc.body.appendChild(second);
  doc.body.appendChild(missing);
  doc.body.appendChild(unnamed);
  const { errors, value: result } = captureErrors(() =>
    autoMountTsxIslands(
      { "counter-card": makeComponent() },
      { doc: asDoc(doc) },
    ),
  );

  assertEquals(result.mounted.length, 1);
  assertEquals(first.textContent, "A0Open");
  assertEquals(second.textContent, "");
  assertEquals(missing.textContent, "");
  assertEquals(errors, [
    `insular: invalid props for island "counter-card": ${invalidPropsMessage("not json")}`,
  ]);
  result.destroy();
  assertEquals(first.childNodes.length, 0);
});

test("autoMountTsxIslands seeds state from data-insular-props and data-props", () => {
  const doc = new MockDocument();
  const cases = [
    {
      name: "server props",
      attributes: {
        "data-insular-props": '{"label":"A","state":{"kind":"idle","count":2}}',
      },
      expected: "A2Open",
    },
    {
      name: "server props win over data-props",
      attributes: {
        "data-props": '{"label":"L","state":{"kind":"idle","count":4}}',
        "data-insular-props": '{"label":"P","state":{"kind":"idle","count":3}}',
      },
      expected: "P3Open",
    },
    {
      name: "data-props fallback",
      attributes: {
        "data-props": '{"label":"B","state":{"kind":"idle","count":1}}',
      },
      expected: "B1Open",
    },
    {
      name: "empty server props fall back to data-props",
      attributes: {
        "data-insular-props": "",
        "data-props": '{"label":"E","state":{"kind":"idle","count":5}}',
      },
      expected: "E5Open",
    },
    {
      name: "empty server props without data-props",
      attributes: { "data-insular-props": "" },
      expected: "0Open",
    },
  ];
  const roots = cases.map((testCase) => {
    const root = doc.createElement("div");

    root.setAttribute("data-insular-component", "counter-card");

    for (const [name, value] of Object.entries(testCase.attributes)) {
      root.setAttribute(name, value);
    }

    doc.body.appendChild(root);

    return root;
  });
  const { errors, value: result } = captureErrors(() =>
    autoMountTsxIslands(
      { "counter-card": makeComponent() },
      { doc: asDoc(doc) },
    ),
  );

  assertEquals(errors, []);
  assertEquals(result.mounted.length, cases.length);

  cases.forEach((testCase, index) => {
    assertEquals(roots[index].textContent, testCase.expected, testCase.name);
  });

  result.destroy();
});

test.each<{
  readonly name: string;
  readonly attributes: Readonly<Record<string, string>>;
  readonly raw: string;
}>([
  {
    name: "null server props",
    attributes: { "data-insular-props": "null" },
    raw: "null",
  },
  {
    name: "array server props",
    attributes: { "data-insular-props": "[]" },
    raw: "[]",
  },
  {
    name: "malformed server props",
    attributes: { "data-insular-props": "{" },
    raw: "{",
  },
  {
    name: "malformed data-props",
    attributes: { "data-props": "not json" },
    raw: "not json",
  },
  {
    name: "malformed server props do not fall back to data-props",
    attributes: {
      "data-insular-props": "{",
      "data-props": '{"label":"F","state":{"kind":"idle","count":5}}',
    },
    raw: "{",
  },
])(
  "autoMountTsxIslands logs malformed props and skips $name",
  ({ attributes, raw }) => {
    const doc = new MockDocument();
    const root = doc.createElement("div");
    root.setAttribute("data-insular-component", "counter-card");

    for (const [name, value] of Object.entries(attributes)) {
      root.setAttribute(name, value);
    }

    doc.body.appendChild(root);
    const { errors, value: result } = captureErrors(() =>
      autoMountTsxIslands(
        { "counter-card": makeComponent() },
        { doc: asDoc(doc) },
      ),
    );

    assertEquals(errors, [
      `insular: invalid props for island "counter-card": ${invalidPropsMessage(raw)}`,
    ]);
    assertEquals(result.mounted.length, 0);
    assertEquals(root.textContent, "");
    result.destroy();
  },
);

test("mountTsxComponent forwards keydown salt transitions with the key", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const keys: string[] = [];
  const component: TsxComponent<{ label: string }, { kind: string }> = {
    name: "dialog",
    state: {
      initial: { kind: "idle" },
      variants: [{ kind: "idle" }],
    },
    transitions: {
      escape: ({ state, event }) => {
        keys.push((event as KeyboardEvent).key);
        return { kind: state.kind === "idle" ? "closed" : "idle" };
      },
    },
    render: ({ state }) =>
      h("div", { salt: { keydown: "escape" } }, state.kind),
  };
  const mounted = mountTsxComponent(
    component,
    asElement(root),
    { label: "x" },
    { doc: asDoc(doc) },
  );
  const view = root.firstChild as unknown as MockElement;
  const event = new MockEvent("keydown", {
    bubbles: true,
    cancelable: true,
  }) as unknown as { key: string };
  event.key = "Escape";
  view.dispatchEvent(event as unknown as Event);
  assertEquals(keys, ["Escape"]);
  assertEquals(root.textContent, "closed");
  mounted.destroy();
});

test("mountTsxComponent mounts, patches and destroys fragment views", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  type Item = { readonly id: string; readonly label: string };
  type FragmentState = { readonly items: readonly Item[] };

  const component: TsxComponent<Record<string, never>, FragmentState> = {
    name: "fragment-list",
    state: {
      initial: {
        items: [
          { id: "a", label: "A" },
          { id: "b", label: "B" },
        ],
      },
      variants: [
        {
          items: [
            { id: "a", label: "A" },
            { id: "b", label: "B" },
          ],
        },
      ],
    },
    transitions: {
      reverse: () => ({
        items: [
          { id: "b", label: "B2" },
          { id: "a", label: "A2" },
        ],
      }),
    },
    render: ({ state }) =>
      fragment(
        ...state.items.map((item) =>
          h("li", { key: item.id, class: item.id }, item.label),
        ),
        h("button", { type: "button", salt: { click: "reverse" } }, "go"),
      ),
  };
  const mounted = mountTsxComponent(
    component,
    asElement(root),
    {},
    { doc: asDoc(doc) },
  );

  assertEquals(root.childNodes.length, 3);
  assertEquals(root.childNodes[0].textContent, "A");
  assertEquals(root.childNodes[1].textContent, "B");
  const first = root.childNodes[0];
  const second = root.childNodes[1];
  const button = root.querySelectorAll("button")[0];

  button.dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(root.childNodes.length, 3);
  assertSame(root.childNodes[0], second);
  assertSame(root.childNodes[1], first);
  assertEquals(root.childNodes[0].textContent, "B2");
  assertEquals(root.childNodes[1].textContent, "A2");
  assert(root.childNodes[2] === button);

  mounted.destroy();
  assertEquals(root.childNodes.length, 0);
});

test("autoMountTsxIslands mounts a component with a fragment view", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  root.setAttribute("data-insular-component", "pairs");
  root.setAttribute("data-props", '{"label":"Hi"}');
  doc.body.appendChild(root);
  const component: TsxComponent<Props, State> = {
    ...makeComponent(),
    name: "pairs",
    render: ({ props }) =>
      fragment(
        h("p", null, props.label),
        h("span", { class: "extra" }, "extra"),
      ),
  };

  const result = autoMountTsxIslands({ pairs: component }, { doc: asDoc(doc) });

  assertEquals(root.childNodes.length, 2);
  assertEquals(root.childNodes[0].nodeName, "P");
  assertEquals(root.childNodes[0].textContent, "Hi");
  assertEquals(root.childNodes[1].nodeName, "SPAN");
  assertEquals(root.childNodes[1].textContent, "extra");
  result.destroy();
  assertEquals(root.childNodes.length, 0);
});

test("hydration comparison concatenates markup from fragment views", () => {
  const doc = new MockDocument();
  const component: TsxComponent<
    Record<string, never>,
    Record<string, never>
  > = {
    name: "fragment-card",
    state: { initial: {}, variants: [{}] },
    transitions: {},
    render: () =>
      fragment(h("p", {}, "a"), h("span", { class: "extra" }, "b"), "tail"),
  };

  const matching = doc.createElement("div");
  doc.body.appendChild(matching);
  const serverP = doc.createElement("p");
  serverP.textContent = "a";
  const serverSpan = doc.createElement("span");
  serverSpan.setAttribute("class", "extra");
  serverSpan.textContent = "b";
  matching.appendChild(serverP);
  matching.appendChild(serverSpan);
  matching.appendChild(doc.createTextNode("tail"));
  const matchingMismatches: unknown[] = [];
  matching.addEventListener("insular:hydration-mismatch", (event) => {
    matchingMismatches.push(event);
  });
  const mounted = mountTsxComponent(
    component,
    asElement(matching),
    {},
    { doc: asDoc(doc), hydrate: true },
  );
  assertEquals(matchingMismatches.length, 0);
  mounted.destroy();

  const differing = doc.createElement("div");
  doc.body.appendChild(differing);
  const wrong = doc.createElement("p");
  wrong.textContent = "wrong";
  differing.appendChild(wrong);
  const mismatches: unknown[] = [];
  differing.addEventListener("insular:hydration-mismatch", (event) => {
    mismatches.push((event as CustomEvent).detail);
  });
  const mismatched = mountTsxComponent(
    component,
    asElement(differing),
    {},
    { doc: asDoc(doc), hydrate: true },
  );
  assertEquals(mismatches, [
    {
      expected: '<p>a</p><span class="extra">b</span>tail',
      actual: "<p>wrong</p>",
    },
  ]);
  mismatched.destroy();
});

test("bridge transitions with effects emit bridge first and then run effects", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const order: string[] = [];
  root.addEventListener("insular:bridge", () => order.push("bridge"));
  root.addEventListener("after-bridge", (event) => {
    order.push(`effect:${(event as CustomEvent).detail.ok}`);
  });
  const component: TsxComponent<Props, State> = {
    ...makeComponent(),
    transitions: {
      ...makeComponent().transitions,
      open: () => ({
        bridge: { target: "#panel", swap: "innerHTML", history: "push" },
        effects: [emitEvent("after-bridge", { ok: true })],
      }),
    },
  };
  const mounted = mountTsxComponent(
    component,
    asElement(root),
    { label: "x" },
    { doc: asDoc(doc) },
  );
  const section = root.firstChild as unknown as MockElement;

  section
    .querySelectorAll("button")[1]
    .dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(order, ["bridge", "effect:true"]);
  assertEquals(root.textContent.includes("x0"), true);
  mounted.destroy();
});
