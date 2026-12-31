/**
 * Client-side parity table for declarative TSX bindings.
 *
 * Mirrors the server table in `crates/insular/src/site/tsx/binding_tests.rs`:
 * the same component state renders the same attributes, VNode props, text and
 * patch result through `h()` and `diffpatch`.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
import { create, patch } from "../src/diffpatch.ts";
import { h } from "../src/vdom.ts";
import type { ElementNode, VNode } from "../src/vdom.ts";
import { MockDocument, MockElement } from "./dom-mock.ts";

interface BindingState {
  readonly kind: "idle" | "closing" | "closed";
  readonly open: boolean;
  readonly label?: string;
}

function view(state: BindingState): ElementNode {
  const closing = state.kind === "closing";
  const classes = [
    "panel",
    closing && "panel--closing",
    { "is-open": state.open },
  ];
  const classMap = { "is-open": state.open, "is-closing": closing };

  return h(
    "div",
    {
      class: classes,
      hidden: state.kind === "closed",
      "aria-expanded": state.open ? "true" : "false",
      "data-kind": state.kind ? state.kind : "idle",
    },
    [
      h("p", { class: classMap }, state.open ? "Open" : "Closed"),
      h("span", {}, state.label ?? "Untitled"),
    ],
  );
}

interface BindingCase {
  readonly name: string;
  readonly state: BindingState;
  readonly expected: {
    readonly class: string | null;
    readonly hidden: string | null;
    readonly ariaExpanded: string | null;
    readonly dataKind: string | null;
    readonly paragraphClass: string | null;
    readonly text: string;
  };
}

const cases: readonly BindingCase[] = [
  {
    name: "closing",
    state: { kind: "closing", open: false },
    expected: {
      class: "panel panel--closing",
      hidden: null,
      ariaExpanded: "false",
      dataKind: "closing",
      paragraphClass: "is-closing",
      text: "ClosedUntitled",
    },
  },
  {
    name: "open",
    state: { kind: "idle", open: true, label: "Hi" },
    expected: {
      class: "panel is-open",
      hidden: null,
      ariaExpanded: "true",
      dataKind: "idle",
      paragraphClass: "is-open",
      text: "OpenHi",
    },
  },
  {
    name: "closed",
    state: { kind: "closed", open: false },
    expected: {
      class: "panel",
      hidden: "",
      ariaExpanded: "false",
      dataKind: "closed",
      paragraphClass: "",
      text: "ClosedUntitled",
    },
  },
];

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function assertRendered(
  element: MockElement,
  expected: BindingCase["expected"],
): void {
  assertEquals(element.getAttribute("class"), expected.class);
  assertEquals(element.getAttribute("hidden"), expected.hidden);
  assertEquals(element.getAttribute("aria-expanded"), expected.ariaExpanded);
  assertEquals(element.getAttribute("data-kind"), expected.dataKind);
  assertEquals(
    element.children[0].getAttribute("class"),
    expected.paragraphClass,
  );
  assertEquals(element.textContent, expected.text);
}

test.each(cases)(
  "binding parity table $name renders matching props and attributes",
  ({ state, expected }) => {
    const vnode = view(state);
    assertEquals(vnode.props.class, expected.class);
    assertEquals(vnode.props.hidden === true ? "" : null, expected.hidden);
    assertEquals(vnode.props["aria-expanded"], expected.ariaExpanded);
    assertEquals(vnode.props["data-kind"], expected.dataKind);

    const doc = new MockDocument();
    const element = create(vnode, asDoc(doc)) as unknown as MockElement;
    assertRendered(element, expected);
  },
);

test("binding parity table patches between states", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  let previous: VNode = view(cases[0].state);
  const element = create(previous, asDoc(doc)) as unknown as MockElement;
  root.appendChild(element);

  for (const nextCase of [cases[1], cases[2], cases[0]]) {
    const next = view(nextCase.state);
    patch(root.firstChild as unknown as Node, next, previous, asDoc(doc));
    previous = next;
    assertRendered(
      root.firstChild as unknown as MockElement,
      nextCase.expected,
    );
  }
});

interface ExtendedState {
  readonly flag: boolean;
}

function extendedView(state: ExtendedState): ElementNode {
  const classMap = { ["__proto__"]: state.flag, "is-open": state.flag };

  return h(
    "div",
    {
      class: ["panel", state.flag && "panel--closing", classMap],
      "data-config": {
        z: { b: state.flag, a: 1 },
        a: 2,
      },
      "data-tags": ["x}}y", "z{{"],
      title: state.flag ? "a}}b" : "c{{d",
    },
    [
      h("i", {}, state.flag && false),
      h("b", {}, state.flag && null),
      h("span", {}, state.flag && "note"),
      h("em", {}, state.flag ? "t}}u" : "v{{w"),
    ],
  );
}

interface ExtendedCase {
  readonly name: string;
  readonly state: ExtendedState;
  readonly expected: {
    readonly class: string;
    readonly dataConfig: string;
    readonly dataTags: string;
    readonly title: string;
    readonly text: string;
  };
}

const extendedCases: readonly ExtendedCase[] = [
  {
    name: "true",
    state: { flag: true },
    expected: {
      class: "panel panel--closing __proto__ is-open",
      dataConfig: '{"a":2,"z":{"a":1,"b":true}}',
      dataTags: '["x}}y","z{{"]',
      title: "a}}b",
      text: "notet}}u",
    },
  },
  {
    name: "false",
    state: { flag: false },
    expected: {
      class: "panel",
      dataConfig: '{"a":2,"z":{"a":1,"b":false}}',
      dataTags: '["x}}y","z{{"]',
      title: "c{{d",
      text: "v{{w",
    },
  },
];

test.each(extendedCases)(
  "extended binding parity table $name canonicalizes props and text",
  ({ state, expected }) => {
    const vnode = extendedView(state);
    assertEquals(vnode.props.class, expected.class);
    assertEquals(vnode.props["data-config"], expected.dataConfig);
    assertEquals(vnode.props["data-tags"], expected.dataTags);
    assertEquals(vnode.props.title, expected.title);

    const doc = new MockDocument();
    const element = create(vnode, asDoc(doc)) as unknown as MockElement;
    assertEquals(element.getAttribute("class"), expected.class);
    assertEquals(element.getAttribute("data-config"), expected.dataConfig);
    assertEquals(element.getAttribute("data-tags"), expected.dataTags);
    assertEquals(element.getAttribute("title"), expected.title);
    assertEquals(element.textContent, expected.text);
  },
);

test("extended binding parity table patches between false and true", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  let previous: VNode = extendedView(extendedCases[0].state);
  const element = create(previous, asDoc(doc)) as unknown as MockElement;
  root.appendChild(element);

  for (const nextCase of [extendedCases[1], extendedCases[0]]) {
    const next = extendedView(nextCase.state);
    patch(root.firstChild as unknown as Node, next, previous, asDoc(doc));
    previous = next;
    const patched = root.firstChild as unknown as MockElement;
    assertEquals(patched.getAttribute("class"), nextCase.expected.class);
    assertEquals(
      patched.getAttribute("data-config"),
      nextCase.expected.dataConfig,
    );
    assertEquals(patched.getAttribute("data-tags"), nextCase.expected.dataTags);
    assertEquals(patched.getAttribute("title"), nextCase.expected.title);
    assertEquals(patched.textContent, nextCase.expected.text);
  }
});
