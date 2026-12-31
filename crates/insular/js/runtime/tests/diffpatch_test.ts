/**
 * Tests for diff/patch against the DOM mock.
 *
 * @module
 */

import { AssertionError, assert, assertEquals, assertSame } from "./assert.ts";
import { captureFocus, create, patch, restoreFocus } from "../src/diffpatch.ts";
import { fragment, h, raw, text } from "../src/vdom.ts";
import type { Child, VNode } from "../src/vdom.ts";
import {
  DOCUMENT_FRAGMENT_NODE,
  MockDocument,
  MockElement,
} from "./dom-mock.ts";
import type { MockNode } from "./dom-mock.ts";

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asNode(el: MockElement): Node {
  return el as unknown as Node;
}

function asMockElement(node: MockNode | Node): MockElement {
  return node as unknown as MockElement;
}

function asMockNode(node: MockNode | Node): MockNode {
  return node as unknown as MockNode;
}

function required<T>(value: T | null, message = "expected non-null"): T {
  if (value === null) {
    throw new AssertionError(message);
  }

  return value;
}

interface CreateCase {
  readonly name: string;
  readonly vnode: VNode;
  readonly expected:
    | { readonly kind: "null" }
    | { readonly kind: "text"; readonly text: string }
    | {
        readonly kind: "element";
        readonly tag: string;
        readonly text?: string;
        readonly html?: string;
        readonly childCount?: number;
      };
}

test.each<CreateCase>([
  {
    name: "creates null for a null vnode",
    vnode: null,
    expected: { kind: "null" },
  },
  {
    name: "creates a text node",
    vnode: text("plain"),
    expected: { kind: "text", text: "plain" },
  },
  {
    name: "creates an empty text node",
    vnode: text(""),
    expected: { kind: "text", text: "" },
  },
  {
    name: "creates a raw HTML wrapper",
    vnode: raw("<b>bold</b>"),
    expected: { kind: "element", tag: "SPAN", html: "<b>bold</b>" },
  },
  {
    name: "creates an empty raw HTML wrapper",
    vnode: raw(""),
    expected: { kind: "element", tag: "SPAN", html: "" },
  },
  {
    name: "creates an element tree",
    vnode: h("div", { class: "box" }, [h("span", {}, "hi")]),
    expected: { kind: "element", tag: "DIV", text: "hi", childCount: 1 },
  },
  {
    name: "creates an empty element",
    vnode: h("p"),
    expected: { kind: "element", tag: "P", text: "", childCount: 0 },
  },
  {
    name: "skips null children when creating an element",
    vnode: {
      kind: "element",
      tag: "div",
      props: {},
      children: [null, text("x")],
    },
    expected: { kind: "element", tag: "DIV", text: "x", childCount: 1 },
  },
  {
    name: "creates nested element children",
    vnode: h("ul", {}, [h("li", {}, "a"), h("li", {}, "b")]),
    expected: { kind: "element", tag: "UL", text: "ab", childCount: 2 },
  },
])("create $name", ({ vnode, expected }) => {
  const doc = new MockDocument();
  const node = create(vnode, asDoc(doc));

  if (expected.kind === "null") {
    assertEquals(node, null);
    return;
  }

  const mock = asMockNode(required(node, "expected a created node"));

  if (expected.kind === "text") {
    assertEquals(mock.nodeType, 3);
    assertEquals(mock.textContent, expected.text);
    return;
  }

  const el = asMockElement(mock);

  assertEquals(el.tagName, expected.tag);

  if (expected.text !== undefined) {
    assertEquals(el.textContent, expected.text);
  }

  if (expected.html !== undefined) {
    assertEquals(el.innerHTML, expected.html);
  }

  if (expected.childCount !== undefined) {
    assertEquals(el.childNodes.length, expected.childCount);
  }
});

interface CreatePropsCase {
  readonly name: string;
  readonly props: Record<string, unknown>;
  readonly expected: Record<string, string | null>;
}

test.each<CreatePropsCase>([
  {
    name: "applies string attributes",
    props: { class: "box" },
    expected: { class: "box" },
  },
  {
    name: "stringifies number zero",
    props: { "data-count": 0 },
    expected: { "data-count": "0" },
  },
  {
    name: "preserves empty string attributes",
    props: { title: "" },
    expected: { title: "" },
  },
  {
    name: "sets true attributes as bare attributes",
    props: { disabled: true },
    expected: { disabled: "" },
  },
  {
    name: "omits false attributes",
    props: { hidden: false },
    expected: { hidden: null },
  },
  {
    name: "omits null attributes",
    props: { title: null },
    expected: { title: null },
  },
  {
    name: "omits undefined attributes",
    props: { title: undefined },
    expected: { title: null },
  },
  {
    name: "stringifies object attributes as sorted JSON",
    props: { data: { z: 1, a: 2 } },
    expected: { data: '{"a":2,"z":1}' },
  },
  {
    name: "stringifies array attributes as JSON",
    props: { data: [1, 2] },
    expected: { data: "[1,2]" },
  },
  {
    name: "ignores the key prop",
    props: { key: "k" },
    expected: { key: null },
  },
  {
    name: "writes non-function on* props as attributes",
    props: { onclick: "alert(1)" },
    expected: { onclick: "alert(1)" },
  },
])("create $name", ({ props, expected }) => {
  const doc = new MockDocument();
  const node = asMockElement(
    required(create(h("div", props), asDoc(doc)), "expected element"),
  );

  for (const [name, value] of Object.entries(expected)) {
    assertEquals(node.getAttribute(name), value, name);
  }
});

interface PatchTransitionCase {
  readonly name: string;
  readonly dom: VNode;
  readonly old: VNode;
  readonly next: VNode;
  readonly expected: "removed" | "same" | "replaced";
  readonly expectedTag?: string;
  readonly expectedText?: string;
  readonly expectedHtml?: string;
}

const sameReferenceView = h("p", {}, "same");

test.each<PatchTransitionCase>([
  {
    name: "removes an element when the new vnode is null",
    dom: h("p", {}, "x"),
    old: h("p", {}, "x"),
    next: null,
    expected: "removed",
  },
  {
    name: "removes a text node when the new vnode is null",
    dom: text("x"),
    old: text("x"),
    next: null,
    expected: "removed",
  },
  {
    name: "replaces an element when the old vnode is null",
    dom: h("p", {}, "old"),
    old: null,
    next: h("p", {}, "new"),
    expected: "replaced",
    expectedTag: "P",
    expectedText: "new",
  },
  {
    name: "replaces an element with text when the old vnode is null",
    dom: h("p", {}, "old"),
    old: null,
    next: text("new"),
    expected: "replaced",
    expectedText: "new",
  },
  {
    name: "patches an element in place for the same tag",
    dom: h("p", { class: "a" }, "old"),
    old: h("p", { class: "a" }, "old"),
    next: h("p", { class: "b" }, "new"),
    expected: "same",
    expectedTag: "P",
    expectedText: "new",
  },
  {
    name: "patches an element in place with undefined keys",
    dom: h("div", {}, "a"),
    old: h("div", {}, "a"),
    next: h("div", {}, "b"),
    expected: "same",
    expectedTag: "DIV",
    expectedText: "b",
  },
  {
    name: "swaps elements for different tags",
    dom: h("span", {}, "x"),
    old: h("span", {}, "x"),
    next: h("strong", {}, "x"),
    expected: "replaced",
    expectedTag: "STRONG",
    expectedText: "x",
  },
  {
    name: "swaps elements for different keys",
    dom: h("li", { key: "a" }, "x"),
    old: h("li", { key: "a" }, "x"),
    next: h("li", { key: "b" }, "x"),
    expected: "replaced",
    expectedTag: "LI",
    expectedText: "x",
  },
  {
    name: "patches elements with the same key in place",
    dom: h("li", { key: "a" }, "x"),
    old: h("li", { key: "a" }, "x"),
    next: h("li", { key: "a" }, "y"),
    expected: "same",
    expectedTag: "LI",
    expectedText: "y",
  },
  {
    name: "swaps an element for text",
    dom: h("p", {}, "x"),
    old: h("p", {}, "x"),
    next: text("x"),
    expected: "replaced",
    expectedText: "x",
  },
  {
    name: "swaps text for an element",
    dom: text("x"),
    old: text("x"),
    next: h("p", {}, "x"),
    expected: "replaced",
    expectedTag: "P",
    expectedText: "x",
  },
  {
    name: "keeps an identical text node",
    dom: text("same"),
    old: text("same"),
    next: text("same"),
    expected: "same",
    expectedText: "same",
  },
  {
    name: "swaps text when the value changes",
    dom: text("old"),
    old: text("old"),
    next: text("new"),
    expected: "replaced",
    expectedText: "new",
  },
  {
    name: "keeps an identical raw node",
    dom: raw("<b>x</b>"),
    old: raw("<b>x</b>"),
    next: raw("<b>x</b>"),
    expected: "same",
    expectedTag: "SPAN",
    expectedHtml: "<b>x</b>",
  },
  {
    name: "swaps raw HTML when the markup changes",
    dom: raw("<b>x</b>"),
    old: raw("<b>x</b>"),
    next: raw("<i>y</i>"),
    expected: "replaced",
    expectedTag: "SPAN",
    expectedHtml: "<i>y</i>",
  },
  {
    name: "swaps text for raw HTML",
    dom: text("<b>x</b>"),
    old: text("<b>x</b>"),
    next: raw("<b>x</b>"),
    expected: "replaced",
    expectedTag: "SPAN",
    expectedHtml: "<b>x</b>",
  },
  {
    name: "swaps raw HTML for text",
    dom: raw("<b>x</b>"),
    old: raw("<b>x</b>"),
    next: text("plain"),
    expected: "replaced",
    expectedText: "plain",
  },
  {
    name: "patches the same vnode reference in place",
    dom: sameReferenceView,
    old: sameReferenceView,
    next: sameReferenceView,
    expected: "same",
    expectedTag: "P",
    expectedText: "same",
  },
])("patch $name", (testCase) => {
  const doc = new MockDocument();
  const parent = doc.createElement("div");
  const oldNode = required(create(testCase.dom, asDoc(doc)), "old node");

  parent.appendChild(oldNode as unknown as MockElement);

  const result = patch(oldNode, testCase.next, testCase.old, asDoc(doc));

  if (testCase.expected === "removed") {
    assertEquals(result, null);
    assertEquals(parent.childNodes.length, 0);
    return;
  }

  const newNode = required(result, "expected patch result");

  if (testCase.expected === "same") {
    assertSame(newNode, oldNode);
  } else {
    assert(newNode !== oldNode, "expected node to be replaced");
  }

  assertSame(parent.childNodes[0], newNode as unknown as MockNode);

  if (testCase.expectedText !== undefined) {
    assertEquals(asMockNode(newNode).textContent, testCase.expectedText);
  }

  if (testCase.expectedTag !== undefined) {
    assertEquals(asMockElement(newNode).tagName, testCase.expectedTag);
  }

  if (testCase.expectedHtml !== undefined) {
    assertEquals(asMockElement(newNode).innerHTML, testCase.expectedHtml);
  }
});

interface AttrPatchCase {
  readonly name: string;
  readonly oldProps: Record<string, unknown>;
  readonly newProps: Record<string, unknown>;
  readonly expected: Record<string, string | null>;
}

test.each<AttrPatchCase>([
  {
    name: "adds a new attribute",
    oldProps: {},
    newProps: { title: "hi" },
    expected: { title: "hi" },
  },
  {
    name: "updates an existing attribute",
    oldProps: { id: "a" },
    newProps: { id: "b" },
    expected: { id: "b" },
  },
  {
    name: "removes attributes absent from the new props",
    oldProps: { id: "a", class: "x" },
    newProps: { id: "a" },
    expected: { id: "a", class: null },
  },
  {
    name: "sets true attributes as bare attributes",
    oldProps: {},
    newProps: { disabled: true },
    expected: { disabled: "" },
  },
  {
    name: "updates a string attribute to true",
    oldProps: { disabled: "no" },
    newProps: { disabled: true },
    expected: { disabled: "" },
  },
  {
    name: "removes an attribute on false",
    oldProps: { hidden: true },
    newProps: { hidden: false },
    expected: { hidden: null },
  },
  {
    name: "removes an attribute on null",
    oldProps: { title: "x" },
    newProps: { title: null },
    expected: { title: null },
  },
  {
    name: "removes an attribute on undefined",
    oldProps: { title: "x" },
    newProps: { title: undefined },
    expected: { title: null },
  },
  {
    name: "stringifies zero",
    oldProps: {},
    newProps: { "data-count": 0 },
    expected: { "data-count": "0" },
  },
  {
    name: "preserves empty string attributes",
    oldProps: { title: "x" },
    newProps: { title: "" },
    expected: { title: "" },
  },
  {
    name: "stringifies object attributes as sorted JSON",
    oldProps: {},
    newProps: { data: { z: 1, a: 2 } },
    expected: { data: '{"a":2,"z":1}' },
  },
  {
    name: "ignores the key prop while patching",
    oldProps: { key: "k" },
    newProps: { key: "k", title: "x" },
    expected: { key: null, title: "x" },
  },
  {
    name: "writes non-function on* props as attributes",
    oldProps: {},
    newProps: { onclick: "alert(1)" },
    expected: { onclick: "alert(1)" },
  },
])("patch attributes $name", ({ oldProps, newProps, expected }) => {
  const doc = new MockDocument();
  const oldView = h("div", oldProps);
  const node = asMockElement(
    required(create(oldView, asDoc(doc)), "expected element"),
  );
  const newView = h("div", newProps);
  const result = patch(asNode(node), newView, oldView, asDoc(doc));

  assertSame(result, asNode(node));

  for (const [name, value] of Object.entries(expected)) {
    assertEquals(node.getAttribute(name), value, name);
  }
});

interface ListenerCase {
  readonly name: string;
  readonly oldChoice: "none" | "old";
  readonly newChoice: "none" | "null" | "old" | "new";
  readonly key: "onclick" | "onClick" | "onKeyDown";
  readonly event: "click" | "keydown";
  readonly before: { readonly old: number; readonly new: number };
  readonly after: { readonly old: number; readonly new: number };
}

test.each<ListenerCase>([
  {
    name: "attaches a listener during create",
    oldChoice: "old",
    newChoice: "old",
    key: "onclick",
    event: "click",
    before: { old: 1, new: 0 },
    after: { old: 2, new: 0 },
  },
  {
    name: "removes a listener when the prop disappears",
    oldChoice: "old",
    newChoice: "none",
    key: "onclick",
    event: "click",
    before: { old: 1, new: 0 },
    after: { old: 1, new: 0 },
  },
  {
    name: "removes a listener when set to null",
    oldChoice: "old",
    newChoice: "null",
    key: "onclick",
    event: "click",
    before: { old: 1, new: 0 },
    after: { old: 1, new: 0 },
  },
  {
    name: "replaces a listener when the handler changes",
    oldChoice: "old",
    newChoice: "new",
    key: "onclick",
    event: "click",
    before: { old: 1, new: 0 },
    after: { old: 1, new: 1 },
  },
  {
    name: "attaches a listener when the prop appears",
    oldChoice: "none",
    newChoice: "new",
    key: "onclick",
    event: "click",
    before: { old: 0, new: 0 },
    after: { old: 0, new: 1 },
  },
  {
    name: "keeps the same listener when the handler is unchanged",
    oldChoice: "old",
    newChoice: "old",
    key: "onclick",
    event: "click",
    before: { old: 1, new: 0 },
    after: { old: 2, new: 0 },
  },
  {
    name: "lowercases camelCase event names",
    oldChoice: "none",
    newChoice: "new",
    key: "onClick",
    event: "click",
    before: { old: 0, new: 0 },
    after: { old: 0, new: 1 },
  },
  {
    name: "lowercases multiword event names",
    oldChoice: "none",
    newChoice: "new",
    key: "onKeyDown",
    event: "keydown",
    before: { old: 0, new: 0 },
    after: { old: 0, new: 1 },
  },
])("listeners $name", (testCase) => {
  const doc = new MockDocument();
  let oldCalls = 0;
  let newCalls = 0;
  const oldHandler = () => {
    oldCalls += 1;
  };
  const newHandler = () => {
    newCalls += 1;
  };
  const oldProps: Record<string, unknown> =
    testCase.oldChoice === "old" ? { [testCase.key]: oldHandler } : {};
  const newProps: Record<string, unknown> =
    testCase.newChoice === "none"
      ? {}
      : testCase.newChoice === "null"
        ? { [testCase.key]: null }
        : testCase.newChoice === "old"
          ? { [testCase.key]: oldHandler }
          : { [testCase.key]: newHandler };
  const oldView = h("button", oldProps, "click");
  const node = asMockElement(
    required(create(oldView, asDoc(doc)), "expected button"),
  );

  node.dispatchEvent(new Event(testCase.event));
  assertEquals(oldCalls, testCase.before.old, "old before patch");
  assertEquals(newCalls, testCase.before.new, "new before patch");

  const newView = h("button", newProps, "click");

  patch(asNode(node), newView, oldView, asDoc(doc));
  node.dispatchEvent(new Event(testCase.event));
  assertEquals(oldCalls, testCase.after.old, "old after patch");
  assertEquals(newCalls, testCase.after.new, "new after patch");
});

test("create materializes a fragment as a document fragment with flattened children", () => {
  const doc = new MockDocument();
  const node = required(
    create(fragment(h("span", {}, "a"), "b", fragment("c")), asDoc(doc)),
    "expected document fragment",
  );
  const mock = asMockNode(node);

  assertEquals(mock.nodeType, DOCUMENT_FRAGMENT_NODE);
  assertEquals(mock.childNodes.length, 3);
  assertEquals(asMockElement(mock.childNodes[0]).tagName, "SPAN");
  assertEquals(mock.childNodes[1].textContent, "b");
  assertEquals(mock.childNodes[2].textContent, "c");
});

test("create flattens fragments nested inside element children", () => {
  const doc = new MockDocument();
  const node = asMockElement(
    required(
      create(
        h("div", {}, [fragment("a", h("span", {}, "b")), fragment("c")]),
        asDoc(doc),
      ),
      "expected element",
    ),
  );

  assertEquals(node.childNodes.length, 3);
  assertEquals(node.childNodes[0].textContent, "a");
  assertEquals(asMockElement(node.childNodes[1]).tagName, "SPAN");
  assertEquals(node.childNodes[2].textContent, "c");
});

test("patch updates, adds and destroys children inside fragments", () => {
  const doc = new MockDocument();
  const oldView = h("div", {}, [
    fragment(h("p", {}, "a"), h("span", {}, "b")),
    fragment("tail"),
  ]);
  const node = asMockElement(
    required(create(oldView, asDoc(doc)), "expected element"),
  );
  const first = node.childNodes[0];
  const second = node.childNodes[1];
  const third = node.childNodes[2];

  const updated = h("div", {}, [
    fragment(h("p", {}, "A"), fragment("tail")),
    h("span", {}, "B"),
  ]);

  patch(asNode(node), updated, oldView, asDoc(doc));
  assertEquals(node.childNodes.length, 3);
  assertSame(node.childNodes[0], first);
  assertEquals(node.childNodes[0].textContent, "A");
  assertSame(node.childNodes[1], third);
  assertEquals(node.childNodes[1].textContent, "tail");
  assertSame(node.childNodes[2], second);
  assertEquals(node.childNodes[2].textContent, "B");

  const empty = h("div", {}, fragment());
  patch(asNode(node), empty, updated, asDoc(doc));
  assertEquals(node.childNodes.length, 0);

  const refilled = h("div", {}, [
    fragment(h("em", {}, "x"), "y"),
    fragment(h("i", {}, "z")),
  ]);
  patch(asNode(node), refilled, empty, asDoc(doc));
  assertEquals(node.childNodes.length, 3);
  assertEquals(asMockElement(node.childNodes[0]).tagName, "EM");
  assertEquals(node.childNodes[1].textContent, "y");
  assertEquals(asMockElement(node.childNodes[2]).tagName, "I");
});

test("keyed children inside nested fragments keep nodes when reordered", () => {
  const doc = new MockDocument();
  const oldView = h("ul", {}, [
    fragment(
      h("li", { key: "a" }, "A"),
      fragment(h("li", { key: "b" }, "B"), h("li", { key: "c" }, "C")),
    ),
  ]);
  const node = asMockElement(
    required(create(oldView, asDoc(doc)), "expected list"),
  );
  const [first, second, third] = node.childNodes;
  const next = h("ul", {}, [
    fragment(
      h("li", { key: "c" }, "C2"),
      h("li", { key: "d" }, "D"),
      h("li", { key: "a" }, "A2"),
    ),
  ]);

  patch(asNode(node), next, oldView, asDoc(doc));
  assertEquals(node.childNodes.length, 3);
  assertSame(node.childNodes[0], third);
  assertSame(node.childNodes[2], first);
  assertEquals(node.childNodes[0].textContent, "C2");
  assertEquals(node.childNodes[1].textContent, "D");
  assertEquals(node.childNodes[2].textContent, "A2");
  assertEquals(second.parentNode, null);
});

interface ChildrenPatchCase {
  readonly name: string;
  readonly oldChildren: Child[];
  readonly newChildren: Child[];
  readonly expectedChildren: Array<{
    readonly tag?: string;
    readonly text: string;
  }>;
}

test.each<ChildrenPatchCase>([
  {
    name: "adds one child",
    oldChildren: [h("li", {}, "a")],
    newChildren: [h("li", {}, "a"), h("li", {}, "b")],
    expectedChildren: [
      { tag: "LI", text: "a" },
      { tag: "LI", text: "b" },
    ],
  },
  {
    name: "adds multiple children",
    oldChildren: [h("li", {}, "a")],
    newChildren: [h("li", {}, "a"), h("li", {}, "b"), h("li", {}, "c")],
    expectedChildren: [
      { tag: "LI", text: "a" },
      { tag: "LI", text: "b" },
      { tag: "LI", text: "c" },
    ],
  },
  {
    name: "removes the last child",
    oldChildren: [h("li", {}, "a"), h("li", {}, "b")],
    newChildren: [h("li", {}, "a")],
    expectedChildren: [{ tag: "LI", text: "a" }],
  },
  {
    name: "removes multiple trailing children",
    oldChildren: [h("li", {}, "a"), h("li", {}, "b"), h("li", {}, "c")],
    newChildren: [h("li", {}, "a")],
    expectedChildren: [{ tag: "LI", text: "a" }],
  },
  {
    name: "removes all children",
    oldChildren: [h("li", {}, "a"), h("li", {}, "b"), h("li", {}, "c")],
    newChildren: [],
    expectedChildren: [],
  },
  {
    name: "patches child text in place",
    oldChildren: [h("li", {}, "a")],
    newChildren: [h("li", {}, "b")],
    expectedChildren: [{ tag: "LI", text: "b" }],
  },
  {
    name: "swaps child tag at the same index",
    oldChildren: [h("span", {}, "x")],
    newChildren: [h("strong", {}, "y")],
    expectedChildren: [{ tag: "STRONG", text: "y" }],
  },
  {
    name: "reorders text children",
    oldChildren: ["a", "b"],
    newChildren: ["b", "a"],
    expectedChildren: [{ text: "b" }, { text: "a" }],
  },
  {
    name: "reorders keyed element children",
    oldChildren: [h("li", { key: "a" }, "A"), h("li", { key: "b" }, "B")],
    newChildren: [h("li", { key: "b" }, "B"), h("li", { key: "a" }, "A")],
    expectedChildren: [
      { tag: "LI", text: "B" },
      { tag: "LI", text: "A" },
    ],
  },
  {
    name: "adds children to an empty element",
    oldChildren: [],
    newChildren: [h("li", {}, "a"), h("li", {}, "b")],
    expectedChildren: [
      { tag: "LI", text: "a" },
      { tag: "LI", text: "b" },
    ],
  },
  {
    name: "patches nested children",
    oldChildren: [h("p", {}, [h("span", {}, "old")])],
    newChildren: [h("p", {}, [h("span", {}, "new")])],
    expectedChildren: [{ tag: "P", text: "new" }],
  },
  {
    name: "patches siblings without disturbing each other",
    oldChildren: [h("p", {}, "a"), h("span", {}, "b")],
    newChildren: [h("p", {}, "A"), h("span", {}, "B")],
    expectedChildren: [
      { tag: "P", text: "A" },
      { tag: "SPAN", text: "B" },
    ],
  },
])("patch children $name", ({ oldChildren, newChildren, expectedChildren }) => {
  const doc = new MockDocument();
  const parent = doc.createElement("div");
  const oldView = h("div", {}, oldChildren);
  const node = asMockElement(
    required(create(oldView, asDoc(doc)), "expected element"),
  );

  parent.appendChild(node as unknown as MockElement);

  const newView = h("div", {}, newChildren);

  patch(asNode(node), newView, oldView, asDoc(doc));
  assertEquals(node.childNodes.length, expectedChildren.length, "child count");

  expectedChildren.forEach((expected, index) => {
    const child = asMockNode(node.childNodes[index]);

    assertEquals(child.textContent, expected.text, `child ${index} text`);

    if (expected.tag !== undefined) {
      assertEquals(
        asMockElement(child).tagName,
        expected.tag,
        `child ${index} tag`,
      );
    }
  });
});

test("keeps keyed DOM nodes when children reorder", () => {
  const doc = new MockDocument();
  const oldView = h("ul", {}, [
    h("li", { key: "a" }, "A"),
    h("li", { key: "b" }, "B"),
    h("li", { key: "c" }, "C"),
  ]);
  const node = required(create(oldView, asDoc(doc)), "expected list");
  const [first, second, third] = node.childNodes;
  const newView = h("ul", {}, [
    h("li", { key: "c" }, "C2"),
    h("li", { key: "a" }, "A"),
    h("li", { key: "d" }, "D"),
  ]);

  patch(asNode(asMockElement(node)), newView, oldView, asDoc(doc));
  const children = node.childNodes;

  assertEquals(children.length, 3);
  assertSame(children[0], third);
  assertSame(children[1], first);
  assertEquals(children[0].textContent, "C2");
  assertEquals(children[2].textContent, "D");
  assertEquals(second.parentNode, null);
});

test("restores focus and selection after replacing the focused input", () => {
  const doc = new MockDocument();
  const oldView = h("input", {
    id: "field",
    "data-focus-key": "query",
    value: "ab",
  });
  const node = required(create(oldView, asDoc(doc)), "expected input");
  doc.body.appendChild(asMockNode(node));
  const input = asMockElement(node);
  input.focus();
  input.setSelectionRange(1, 2);
  const newView = h("input", {
    key: "replacement",
    id: "field",
    "data-focus-key": "query",
    value: "ab",
  });

  patch(asNode(input), newView, oldView, asDoc(doc));
  const active = required(doc.activeElement, "expected restored focus");

  assertEquals(active.getAttribute("data-focus-key"), "query");
  assertEquals(active.selectionStart, 1);
  assertEquals(active.selectionEnd, 2);
  assertEquals(active === input, false);
});

test("restores focus when focus keys and ids need no selector escaping", () => {
  const doc = new MockDocument();
  const oldView = h("input", { id: "field:1", "data-focus-key": 'key"quoted' });
  const node = required(create(oldView, asDoc(doc)), "expected input");
  doc.body.appendChild(asMockNode(node));
  const input = asMockElement(node);
  input.focus();
  const newView = h("input", {
    key: "replacement",
    id: "field:1",
    "data-focus-key": 'key"quoted',
  });

  patch(asNode(input), newView, oldView, asDoc(doc));
  const active = required(doc.activeElement, "expected restored focus");

  assertEquals(active.getAttribute("data-focus-key"), 'key"quoted');
});

test("ignores selection APIs that throw for non-text inputs", () => {
  const doc = new MockDocument();
  const oldView = h("input", { id: "number-field", "data-focus-key": "count" });
  const node = required(create(oldView, asDoc(doc)), "expected input");
  doc.body.appendChild(asMockNode(node));
  const input = asMockElement(node);
  input.focus();
  Object.defineProperty(input, "selectionStart", {
    get() {
      throw new Error("InvalidStateError");
    },
    configurable: true,
  });
  Object.defineProperty(input, "setSelectionRange", {
    value() {
      throw new Error("InvalidStateError");
    },
    configurable: true,
  });

  const snapshot = required(captureFocus(asDoc(doc)), "expected snapshot");

  assertEquals(snapshot.selectionStart, null);
  assertEquals(snapshot.selectionEnd, null);
  restoreFocus(asDoc(doc), {
    ...snapshot,
    selectionStart: 1,
    selectionEnd: 2,
  });
  assertEquals(
    required(doc.activeElement, "expected active input").getAttribute(
      "data-focus-key",
    ),
    "count",
  );
});

test("updates value and checked DOM properties and clears them", () => {
  const doc = new MockDocument();
  const oldView = h("input", { value: "old", checked: false });
  const node = required(create(oldView, asDoc(doc)), "expected input");
  const control = node as unknown as {
    value?: string;
    checked?: boolean;
    setAttribute: (name: string, value: string) => void;
  };
  Object.defineProperty(control, "value", { value: "old", writable: true });
  Object.defineProperty(control, "checked", { value: false, writable: true });

  const nextView = h("input", { value: "new", checked: true });
  patch(asNode(asMockElement(node)), nextView, oldView, asDoc(doc));
  assertEquals(control.value, "new");
  assertEquals(control.checked, true);

  const cleared = h("input", {});
  patch(asNode(asMockElement(node)), cleared, nextView, asDoc(doc));
  assertEquals(control.value, "");
  assertEquals(control.checked, false);
});

test("captureFocus returns null for body focus", () => {
  const doc = new MockDocument();
  const node = required(
    create(h("p", {}, "x"), asDoc(doc)),
    "expected paragraph",
  );
  doc.body.appendChild(asMockNode(node));
  doc.activeElement = doc.body;

  assertEquals(captureFocus(asDoc(doc)), null);
  restoreFocus(asDoc(doc), null);
});
