/**
 * Tests for the virtual DOM constructors.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
import { attrValue, concat, h, raw, text } from "../src/vdom.ts";

Deno.test("h creates an element node", () => {
  const node = h("div", { id: "main" }, ["hello"]);

  assertEquals(node.kind, "element");
  assertEquals(node.tag, "div");
  assertEquals(node.props, { id: "main" });
  assertEquals(node.children.length, 1);
});

Deno.test("text creates a text node", () => {
  const node = text("hello");

  assertEquals(node.kind, "text");
  assertEquals(node.value, "hello");
});

Deno.test("text stringifies values", () => {
  assertEquals(text(42).value, "42");
  assertEquals(text(null).value, "");
  assertEquals(text(true).value, "true");
});

Deno.test("raw creates a raw html node", () => {
  const node = raw("<b>hi</b>");

  assertEquals(node.kind, "raw");
  assertEquals(node.html, "<b>hi</b>");
});

Deno.test("h normalizes nested children", () => {
  const node = h("ul", {}, [
    [h("li", {}, "a")],
    null,
    h("li", {}, "b"),
  ]);

  assertEquals(node.children.length, 2);
  assertEquals((node.children[0] as { tag: string }).tag, "li");
  assertEquals((node.children[1] as { tag: string }).tag, "li");
});

Deno.test("concat joins values treating null as empty", () => {
  assertEquals(concat("Hello ", "world"), "Hello world");
  assertEquals(concat("Count: ", 5), "Count: 5");
  assertEquals(concat("Prefix: ", null, " suffix"), "Prefix:  suffix");
});

Deno.test("attrValue matches insular attribute semantics", () => {
  assertEquals(attrValue(true), true);
  assertEquals(attrValue(false), null);
  assertEquals(attrValue(null), null);
  assertEquals(attrValue(0), "0");
  assertEquals(attrValue("hi"), "hi");
});
