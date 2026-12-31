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
