/**
 * Tests for the virtual DOM constructors.
 *
 * @module
 */

import { AssertionError, assert, assertEquals, assertSame } from "./assert.ts";
import {
  attrValue,
  concat,
  flatten,
  fragment,
  h,
  normalizeClass,
  raw,
  text,
} from "../src/vdom.ts";
import type { Child, VNode } from "../src/vdom.ts";

function assertTextChildren(children: VNode[], expected: string[]): void {
  assertEquals(children.length, expected.length, "child count");

  children.forEach((child, index) => {
    if (child === null || child.kind !== "text") {
      throw new AssertionError(`child ${index} should be a text node`);
    }

    assertEquals(child.value, expected[index], `child ${index}`);
  });
}

interface HShapeCase {
  readonly name: string;
  readonly tag: string;
  readonly props?: Record<string, unknown>;
  readonly key: string | number | undefined;
}

test.each<HShapeCase>([
  {
    name: "omitted props default to an empty object",
    tag: "div",
    key: undefined,
  },
  {
    name: "props without key leave key undefined",
    tag: "p",
    props: { id: "main" },
    key: undefined,
  },
  {
    name: "string key is copied to node.key",
    tag: "li",
    props: { key: "a" },
    key: "a",
  },
  {
    name: "numeric key is copied to node.key",
    tag: "li",
    props: { key: 7 },
    key: 7,
  },
])("h $name", ({ tag, props, key }) => {
  const node = props === undefined ? h(tag) : h(tag, props);

  assertEquals(node.kind, "element");
  assertEquals(node.tag, tag);
  assertEquals(node.children, []);
  assert(
    node.key === key,
    `expected key ${String(key)}, got ${String(node.key)}`,
  );

  if (props === undefined) {
    assertEquals(node.props, {});
    return;
  }

  assertSame(node.props, props);
});

interface HChildrenCase {
  readonly name: string;
  readonly children: Child;
  readonly expected: string[];
}

test.each<HChildrenCase>([
  {
    name: "normalizes null children to none",
    children: null,
    expected: [],
  },
  {
    name: "normalizes undefined children to none",
    children: undefined,
    expected: [],
  },
  {
    name: "normalizes empty arrays to none",
    children: [],
    expected: [],
  },
  {
    name: "normalizes a single string to text",
    children: "hello",
    expected: ["hello"],
  },
  {
    name: "normalizes a single number to text",
    children: 42,
    expected: ["42"],
  },
  {
    name: "normalizes NaN to text",
    children: NaN,
    expected: ["NaN"],
  },
  {
    name: "normalizes true to text",
    children: true,
    expected: ["true"],
  },
  {
    name: "drops false children",
    children: false,
    expected: [],
  },
  {
    name: "normalizes empty strings to empty text nodes",
    children: "",
    expected: [""],
  },
  {
    name: "normalizes arrays of scalars in order and drops false",
    children: ["a", 1, false],
    expected: ["a", "1"],
  },
  {
    name: "drops false inside nested arrays",
    children: ["a", [false, "b"]],
    expected: ["a", "b"],
  },
  {
    name: "flattens nested arrays recursively",
    children: [["a", ["b"]], "c"],
    expected: ["a", "b", "c"],
  },
  {
    name: "skips null and undefined entries in nested arrays",
    children: [null, undefined, "a", [null, ["b"], undefined]],
    expected: ["a", "b"],
  },
])("h $name", ({ children, expected }) => {
  assertTextChildren(h("div", {}, children).children, expected);
});

interface HNullPropsCase {
  readonly name: string;
  readonly props: Record<string, unknown> | null | undefined;
  readonly expected: Record<string, unknown>;
}

test.each<HNullPropsCase>([
  {
    name: "treats null props as an empty object",
    props: null,
    expected: {},
  },
  {
    name: "treats undefined props as an empty object",
    props: undefined,
    expected: {},
  },
  {
    name: "keeps explicit props",
    props: { id: "main" },
    expected: { id: "main" },
  },
])("h $name", ({ props, expected }) => {
  const node = h("div", props);

  assertEquals(node.kind, "element");
  assertEquals(node.props, expected);
  assertEquals(node.children, []);
  assertEquals(node.key, undefined);
});

test("fragment normalizes children and keeps nested fragment nodes", () => {
  const inner = fragment("x");
  const node = fragment("a", null, [h("span", {}, "b"), "c"], inner);
  const [first, second, third, fourth] = node.children;

  assertEquals(node.kind, "fragment");
  assertEquals(node.children.length, 4);

  if (first?.kind !== "text" || third?.kind !== "text") {
    throw new AssertionError("expected text children");
  }

  if (second?.kind !== "element") {
    throw new AssertionError("expected an element child");
  }

  assertSame(fourth, inner);
});

test("h treats the fragment sentinel as a fragment with null-safe props", () => {
  for (const make of [
    () => h(fragment, null, "a", h("b", null, "b")),
    () => h(h.fragment, null, "a", h("b", null, "b")),
  ]) {
    const node = make();
    const [first, second] = node.children;

    assertEquals(node.kind, "fragment");
    assertEquals(node.children.length, 2);

    if (first?.kind !== "text") {
      throw new AssertionError("expected a text child");
    }

    if (second?.kind !== "element") {
      throw new AssertionError("expected an element child");
    }

    assertEquals(second.props, {});
    assertEquals(second.children.length, 1);
  }
});

test("flatten expands nested fragments and drops nulls", () => {
  const span = h("span");
  const nested = [
    null,
    text("a"),
    fragment(span, fragment(null, text("b"))),
    text("c"),
  ];
  const flat = flatten(nested);

  assertEquals(
    flat.map((node) => node?.kind),
    ["text", "element", "text", "text"],
  );
  assertSame(flat[1], span);
});

test("h preserves element, text, and raw child references", () => {
  const span = h("span", {}, "x");
  const textNode = text("y");
  const rawNode = raw("<b>z</b>");
  const node = h("div", {}, [span, textNode, rawNode]);

  assertSame(node.children[0], span);
  assertSame(node.children[1], textNode);
  assertSame(node.children[2], rawNode);

  const single = h("div", {}, span);
  assertSame(single.children[0], span);
});

interface TextCase {
  readonly name: string;
  readonly input: unknown;
  readonly expected: string;
}

test.each<TextCase>([
  { name: "keeps strings unchanged", input: "hello", expected: "hello" },
  { name: "keeps empty strings unchanged", input: "", expected: "" },
  { name: "stringifies numbers", input: 42, expected: "42" },
  { name: "stringifies NaN", input: NaN, expected: "NaN" },
  { name: "stringifies negative zero as zero", input: -0, expected: "0" },
  { name: "stringifies true", input: true, expected: "true" },
  { name: "stringifies false", input: false, expected: "false" },
  { name: "turns null into empty text", input: null, expected: "" },
  { name: "turns undefined into empty text", input: undefined, expected: "" },
  { name: "JSON stringifies objects", input: { a: 1 }, expected: '{"a":1}' },
  {
    name: "JSON stringifies arrays",
    input: [1, "x"],
    expected: '[1,"x"]',
  },
  {
    name: "JSON stringifies nested values",
    input: { a: [true, null] },
    expected: '{"a":[true,null]}',
  },
])("text $name", ({ input, expected }) => {
  const node = text(input);

  assertEquals(node.kind, "text");
  assertEquals(node.value, expected);
});

interface RawCase {
  readonly name: string;
  readonly input: unknown;
  readonly expected: string;
}

test.each<RawCase>([
  {
    name: "preserves HTML strings",
    input: "<b>hi</b>",
    expected: "<b>hi</b>",
  },
  { name: "preserves empty strings", input: "", expected: "" },
  { name: "turns null into empty HTML", input: null, expected: "" },
  { name: "turns undefined into empty HTML", input: undefined, expected: "" },
  { name: "stringifies numbers", input: 42, expected: "42" },
  { name: "stringifies zero", input: 0, expected: "0" },
  { name: "stringifies false", input: false, expected: "false" },
  {
    name: "stringifies objects with default stringification",
    input: { a: 1 },
    expected: "[object Object]",
  },
  {
    name: "stringifies arrays with default stringification",
    input: [1, 2],
    expected: "1,2",
  },
])("raw $name", ({ input, expected }) => {
  const node = raw(input);

  assertEquals(node.kind, "raw");
  assertEquals(node.html, expected);
});

interface ConcatCase {
  readonly name: string;
  readonly values: unknown[];
  readonly expected: string;
}

test.each<ConcatCase>([
  { name: "joins no values into an empty string", values: [], expected: "" },
  {
    name: "joins strings",
    values: ["Hello ", "world"],
    expected: "Hello world",
  },
  {
    name: "joins numbers and booleans",
    values: ["Count: ", 5, true, false],
    expected: "Count: 5truefalse",
  },
  {
    name: "treats null and undefined as empty strings",
    values: ["Prefix: ", null, undefined, " suffix"],
    expected: "Prefix:  suffix",
  },
  { name: "stringifies NaN", values: ["x", NaN], expected: "xNaN" },
  {
    name: "JSON stringifies objects and arrays",
    values: [{ a: 1 }, [1, 2]],
    expected: '{"a":1}[1,2]',
  },
  {
    name: "keeps empty string values as nothing",
    values: ["", "a", ""],
    expected: "a",
  },
])("concat $name", ({ values, expected }) => {
  assertEquals(concat(...values), expected);
});

interface AttrValueCase {
  readonly name: string;
  readonly input: unknown;
  readonly expected: string | boolean | null;
}

test.each<AttrValueCase>([
  { name: "returns bare true for true", input: true, expected: true },
  { name: "omits false as null", input: false, expected: null },
  { name: "omits null as null", input: null, expected: null },
  { name: "omits undefined as null", input: undefined, expected: null },
  { name: "keeps strings", input: "hi", expected: "hi" },
  { name: "keeps empty strings", input: "", expected: "" },
  { name: "stringifies zero", input: 0, expected: "0" },
  { name: "stringifies negative zero as zero", input: -0, expected: "0" },
  { name: "stringifies NaN", input: NaN, expected: "NaN" },
  { name: "stringifies numbers", input: 42, expected: "42" },
  {
    name: "JSON stringifies arrays",
    input: [1, 2],
    expected: "[1,2]",
  },
  {
    name: "JSON stringifies objects",
    input: { a: 1 },
    expected: '{"a":1}',
  },
  {
    name: "canonicalizes nested objects with sorted keys",
    input: { z: 1, nested: { b: true, a: [2, { y: 1, x: 2 }] } },
    expected: '{"nested":{"a":[2,{"x":2,"y":1}],"b":true},"z":1}',
  },
  {
    name: "drops undefined object fields in JSON",
    input: { a: 1, skip: undefined },
    expected: '{"a":1}',
  },
])("attrValue $name", ({ input, expected }) => {
  assertEquals(attrValue(input), expected);
});

interface NormalizeClassCase {
  readonly name: string;
  readonly input: unknown;
  readonly expected: string | boolean | null;
}

test.each<NormalizeClassCase>([
  { name: "keeps strings", input: "panel", expected: "panel" },
  { name: "keeps empty strings", input: "", expected: "" },
  { name: "omits null", input: null, expected: null },
  { name: "omits false", input: false, expected: null },
  { name: "keeps true bare", input: true, expected: true },
  { name: "stringifies numbers", input: 3, expected: "3" },
  {
    name: "joins array entries and drops falsy values",
    input: ["panel", false, null, "", 0, "panel--open"],
    expected: "panel panel--open",
  },
  {
    name: "flattens nested arrays",
    input: ["a", ["b", [false, "c"]], "d"],
    expected: "a b c d",
  },
  {
    name: "keeps truthy object keys in sorted order",
    input: { z: true, a: 1, off: false, empty: "", missing: null },
    expected: "a z",
  },
  {
    name: "treats empty collections in object maps as falsy",
    input: { list: [], map: {}, kept: ["x"] },
    expected: "kept",
  },
  {
    name: "normalizes object maps nested inside arrays",
    input: ["panel", { "is-open": true, "is-closed": false }, ["x"]],
    expected: "panel is-open x",
  },
  {
    name: "keeps an own __proto__ class key",
    input: { ["__proto__"]: true, active: true },
    expected: "__proto__ active",
  },
  { name: "omits empty arrays as empty string", input: [], expected: "" },
  { name: "omits empty objects as empty string", input: {}, expected: "" },
])("normalizeClass $name", ({ input, expected }) => {
  assertEquals(normalizeClass(input), expected);
});

test.each<{ name: string; input: unknown; expected: string }>([
  { name: "array class", input: ["a", false, "b"], expected: "a b" },
  {
    name: "object class",
    input: { active: true, hidden: false },
    expected: "active",
  },
  {
    name: "normalizes nested class array",
    input: ["a", ["b", { c: true }]],
    expected: "a b c",
  },
])("h normalizes $name props", ({ input, expected }) => {
  const node = h("div", { class: input });
  assertEquals(node.props.class, expected);
});

test.each<{ name: string; input: unknown; expected: string }>([
  {
    name: "object attribute",
    input: { z: 1, a: 2 },
    expected: '{"a":2,"z":1}',
  },
  {
    name: "array attribute",
    input: ["x", { b: 1, a: 2 }],
    expected: '["x",{"a":2,"b":1}]',
  },
])("h canonicalizes $name props", ({ input, expected }) => {
  const node = h("div", { "data-config": input });
  assertEquals(node.props["data-config"], expected);
});

test("h canonicalizes nested object props and keeps the original when nothing changes", () => {
  const unchanged = { id: "x" };
  assertSame(h("div", unchanged).props, unchanged);

  const node = h("div", {
    "data-config": { z: { b: 1, a: 2 }, a: 3 },
  });
  assertEquals(node.props["data-config"], '{"a":3,"z":{"a":2,"b":1}}');
});

test("h does not rewrite component props that are plain objects", () => {
  const component = {
    name: "child",
    transitions: {},
    render: () => null,
  };
  const config = { z: 1, a: 2 };
  const node = h(component, { label: "x", config });
  assertEquals(node.kind, "component");
  assertSame(node.props.config, config);
});
