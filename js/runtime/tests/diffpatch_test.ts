/**
 * Tests for diff/patch against the DOM mock.
 *
 * @module
 */

import { assertEquals, assertSame } from "./assert.ts";
import { create, patch } from "../src/diffpatch.ts";
import { h, raw, text } from "../src/vdom.ts";
import { MockDocument, MockElement, MockNode } from "./dom-mock.ts";

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asNode(el: MockElement): Node {
  return el as unknown as Node;
}

function asMockElement(node: MockNode | Node): MockElement {
  return node as unknown as MockElement;
}

Deno.test("create builds an element tree", () => {
  const doc = new MockDocument();
  const node = asMockElement(
    create(h("div", { class: "box" }, [h("span", {}, "hi")]), asDoc(doc))!,
  );

  assertEquals(node.tagName, "DIV");
  assertEquals(node.getAttribute("class"), "box");
  assertEquals(node.childNodes.length, 1);
  assertEquals(asMockElement(node.childNodes[0]).tagName, "SPAN");
  assertEquals(node.textContent, "hi");
});

Deno.test("create builds text and raw nodes", () => {
  const doc = new MockDocument();

  const textNode = create(text("plain"), asDoc(doc));
  assertEquals(textNode?.textContent, "plain");

  const rawNode = asMockElement(create(raw("<b>bold</b>"), asDoc(doc))!);
  assertEquals(rawNode.innerHTML, "<b>bold</b>");
});

Deno.test("patch updates text", () => {
  const doc = new MockDocument();
  const oldView = h("p", {}, "old");
  const node = create(oldView, asDoc(doc))!;

  patch(node, h("p", {}, "new"), oldView, asDoc(doc));

  assertEquals(node.textContent, "new");
});

Deno.test("patch swaps element for different tag", () => {
  const doc = new MockDocument();
  const oldView = h("span", {}, "x");
  const root = doc.createElement("div");
  const node = create(oldView, asDoc(doc))!;

  root.appendChild(node as unknown as MockElement);

  const newNode = patch(
    node,
    h("strong", {}, "x"),
    oldView,
    asDoc(doc),
  )!;

  assertEquals(asMockElement(newNode).tagName, "STRONG");
  assertSame(root.childNodes[0], newNode as unknown as MockNode);
});

Deno.test("patch updates attributes", () => {
  const doc = new MockDocument();
  const oldView = h("div", { id: "a", class: "x" });
  const node = asMockElement(create(oldView, asDoc(doc))!);

  patch(
    asNode(node),
    h("div", { id: "b" }),
    oldView,
    asDoc(doc),
  );

  assertEquals(node.getAttribute("id"), "b");
  assertEquals(node.getAttribute("class"), null);
});

Deno.test("patch updates children", () => {
  const doc = new MockDocument();
  const oldView = h("ul", {}, [h("li", {}, "a")]);
  const node = asMockElement(create(oldView, asDoc(doc))!);

  patch(
    asNode(node),
    h("ul", {}, [h("li", {}, "a"), h("li", {}, "b")]),
    oldView,
    asDoc(doc),
  );

  assertEquals(node.childNodes.length, 2);
  assertEquals(node.textContent, "ab");
});

Deno.test("patch attaches and removes event listeners", () => {
  const doc = new MockDocument();
  let clicked = 0;
  const handler = () => {
    clicked += 1;
  };

  const oldView = h("button", { onclick: handler }, "click");
  const node = asMockElement(create(oldView, asDoc(doc))!);

  node.dispatchEvent(new Event("click"));
  assertEquals(clicked, 1);

  patch(
    asNode(node),
    h("button", {}, "click"),
    oldView,
    asDoc(doc),
  );

  node.dispatchEvent(new Event("click"));
  assertEquals(clicked, 1);
});
