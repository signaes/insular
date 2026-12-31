/**
 * Tests for expression helpers.
 *
 * @module
 */

import { assert, assertEquals, assertSame } from "./assert.ts";
import {
  and,
  coalesce,
  conditional,
  equal,
  get,
  greater,
  greaterEqual,
  less,
  lessEqual,
  not,
  or,
  toList,
  truthy,
} from "../src/expr.ts";

function assertResult(actual: unknown, expected: unknown): void {
  if (typeof expected === "number" && Number.isNaN(expected)) {
    assert(
      typeof actual === "number" && Number.isNaN(actual),
      `expected NaN, got ${String(actual)}`,
    );
    return;
  }

  assertEquals(actual, expected);
}

interface GetCase {
  readonly name: string;
  readonly obj: unknown;
  readonly path: string;
  readonly expected: unknown;
}

test.each<GetCase>([
  {
    name: "returns null for null objects",
    obj: null,
    path: "a",
    expected: null,
  },
  {
    name: "returns null for undefined objects",
    obj: undefined,
    path: "a",
    expected: null,
  },
  {
    name: "returns null for string primitives",
    obj: "string",
    path: "length",
    expected: null,
  },
  {
    name: "returns null for number primitives",
    obj: 42,
    path: "toString",
    expected: null,
  },
  {
    name: "returns null for boolean primitives",
    obj: true,
    path: "valueOf",
    expected: null,
  },
  { name: "reads a direct property", obj: { a: 1 }, path: "a", expected: 1 },
  {
    name: "reads nested object paths",
    obj: { user: { name: "Ada" } },
    path: "user.name",
    expected: "Ada",
  },
  {
    name: "reads nested array indices",
    obj: { user: { ids: [7, 8] } },
    path: "user.ids.1",
    expected: 8,
  },
  {
    name: "reads array index zero",
    obj: { ids: [7, 8] },
    path: "ids.0",
    expected: 7,
  },
  {
    name: "reads objects nested in arrays",
    obj: { items: [{ name: "a" }] },
    path: "items.0.name",
    expected: "a",
  },
  {
    name: "reads numeric object keys",
    obj: { 0: "zero" },
    path: "0",
    expected: "zero",
  },
  {
    name: "returns null for missing properties",
    obj: { user: {} },
    path: "user.missing",
    expected: null,
  },
  {
    name: "returns null for explicitly undefined properties",
    obj: { a: undefined },
    path: "a",
    expected: null,
  },
  {
    name: "returns null for missing intermediates",
    obj: {},
    path: "a.b",
    expected: null,
  },
  {
    name: "returns null for undefined intermediates",
    obj: { a: undefined },
    path: "a.b",
    expected: null,
  },
  {
    name: "returns null for null intermediates",
    obj: { a: null },
    path: "a.b",
    expected: null,
  },
  {
    name: "returns null for primitive intermediates",
    obj: { a: 5 },
    path: "a.b",
    expected: null,
  },
  {
    name: "returns null for primitive array elements with further path",
    obj: [1, 2],
    path: "0.x",
    expected: null,
  },
  {
    name: "returns null for out-of-bounds array indices",
    obj: { ids: [7, 8] },
    path: "ids.5",
    expected: null,
  },
  {
    name: "returns null for negative array indices",
    obj: { ids: [7, 8] },
    path: "ids.-1",
    expected: null,
  },
  {
    name: "returns null for nonnumeric array indices",
    obj: { ids: [7, 8] },
    path: "ids.foo",
    expected: null,
  },
  {
    name: "returns null for extra array path segments",
    obj: { ids: [7, 8] },
    path: "ids.1.5",
    expected: null,
  },
  {
    name: "does not read array length as an index",
    obj: [7, 8],
    path: "length",
    expected: null,
  },
  {
    name: "returns null for an empty path on an object",
    obj: { a: 1 },
    path: "",
    expected: null,
  },
  {
    name: "returns null for consecutive dots",
    obj: { a: { b: 1 } },
    path: "a..b",
    expected: null,
  },
  {
    name: "returns null for a trailing dot",
    obj: { a: { b: 1 } },
    path: "a.b.",
    expected: null,
  },
  {
    name: "preserves false values",
    obj: { a: false },
    path: "a",
    expected: false,
  },
  { name: "preserves zero values", obj: { a: 0 }, path: "a", expected: 0 },
  {
    name: "preserves empty strings",
    obj: { a: "" },
    path: "a",
    expected: "",
  },
  { name: "preserves empty arrays", obj: { a: [] }, path: "a", expected: [] },
  {
    name: "preserves null values",
    obj: { a: null },
    path: "a",
    expected: null,
  },
])("get $name", ({ obj, path, expected }) => {
  assertResult(get(obj, path), expected);
});

interface TruthyCase {
  readonly name: string;
  readonly value: unknown;
  readonly expected: boolean;
}

test.each<TruthyCase>([
  { name: "treats null as falsy", value: null, expected: false },
  { name: "treats undefined as falsy", value: undefined, expected: false },
  { name: "treats false as falsy", value: false, expected: false },
  { name: "treats zero as falsy", value: 0, expected: false },
  { name: "treats negative zero as falsy", value: -0, expected: false },
  { name: "treats 0.0 as falsy", value: 0.0, expected: false },
  { name: "treats empty string as falsy", value: "", expected: false },
  { name: "treats empty arrays as falsy", value: [], expected: false },
  { name: "treats empty objects as falsy", value: {}, expected: false },
  { name: "treats true as truthy", value: true, expected: true },
  { name: "treats positive numbers as truthy", value: 1, expected: true },
  { name: "treats negative numbers as truthy", value: -1, expected: true },
  { name: "treats fractions as truthy", value: 0.5, expected: true },
  { name: "treats NaN as truthy", value: NaN, expected: true },
  { name: "treats Infinity as truthy", value: Infinity, expected: true },
  { name: "treats string zero as truthy", value: "0", expected: true },
  { name: "treats string false as truthy", value: "false", expected: true },
  { name: "treats whitespace as truthy", value: " ", expected: true },
  { name: "treats non-empty arrays as truthy", value: [0], expected: true },
  { name: "treats arrays of null as truthy", value: [null], expected: true },
  {
    name: "treats objects with undefined values as truthy",
    value: { a: undefined },
    expected: true,
  },
  {
    name: "treats functions as truthy",
    value: () => {},
    expected: true,
  },
])("truthy $name", ({ value, expected }) => {
  assertEquals(truthy(value), expected);
});

interface BinaryValueCase {
  readonly name: string;
  readonly left: unknown;
  readonly right: unknown;
  readonly expected: unknown;
}

test.each<BinaryValueCase>([
  {
    name: "uses right when left is null",
    left: null,
    right: "fallback",
    expected: "fallback",
  },
  {
    name: "keeps null when both sides are null",
    left: null,
    right: null,
    expected: null,
  },
  {
    name: "keeps undefined on the left",
    left: undefined,
    right: "fallback",
    expected: undefined,
  },
  {
    name: "keeps false on the left",
    left: false,
    right: "fallback",
    expected: false,
  },
  {
    name: "keeps zero on the left",
    left: 0,
    right: "fallback",
    expected: 0,
  },
  {
    name: "keeps empty string on the left",
    left: "",
    right: "fallback",
    expected: "",
  },
  {
    name: "keeps NaN on the left",
    left: NaN,
    right: "fallback",
    expected: NaN,
  },
  {
    name: "keeps empty array on the left",
    left: [],
    right: ["fallback"],
    expected: [],
  },
  {
    name: "keeps empty object on the left",
    left: {},
    right: { a: 1 },
    expected: {},
  },
])("coalesce $name", ({ left, right, expected }) => {
  assertResult(coalesce(left, right), expected);
});

test.each<BinaryValueCase>([
  {
    name: "returns a truthy left operand",
    left: "first",
    right: "second",
    expected: "first",
  },
  {
    name: "returns true for true left",
    left: true,
    right: false,
    expected: true,
  },
  {
    name: "returns right for false left",
    left: false,
    right: true,
    expected: true,
  },
  {
    name: "returns right for zero left",
    left: 0,
    right: "fallback",
    expected: "fallback",
  },
  {
    name: "returns right for empty string left",
    left: "",
    right: "fallback",
    expected: "fallback",
  },
  {
    name: "returns right for empty array left",
    left: [],
    right: "fallback",
    expected: "fallback",
  },
  {
    name: "returns right for empty object left",
    left: {},
    right: "fallback",
    expected: "fallback",
  },
  {
    name: "returns right for null left",
    left: null,
    right: "fallback",
    expected: "fallback",
  },
  {
    name: "returns right for undefined left",
    left: undefined,
    right: "fallback",
    expected: "fallback",
  },
  {
    name: "returns NaN as a truthy left operand",
    left: NaN,
    right: "fallback",
    expected: NaN,
  },
  {
    name: "returns the right falsy value when both are falsy",
    left: false,
    right: 0,
    expected: 0,
  },
])("or $name", ({ left, right, expected }) => {
  assertResult(or(left, right), expected);
});

test.each<BinaryValueCase>([
  {
    name: "returns false when left is truthy and right is false",
    left: true,
    right: false,
    expected: false,
  },
  {
    name: "returns the falsy left operand",
    left: false,
    right: true,
    expected: false,
  },
  {
    name: "returns the right operand when left is truthy",
    left: 1,
    right: "second",
    expected: "second",
  },
  {
    name: "returns zero left without evaluating right",
    left: 0,
    right: "fallback",
    expected: 0,
  },
  {
    name: "returns empty string left",
    left: "",
    right: "fallback",
    expected: "",
  },
  {
    name: "returns null left",
    left: null,
    right: "fallback",
    expected: null,
  },
  {
    name: "returns undefined left",
    left: undefined,
    right: "fallback",
    expected: undefined,
  },
  {
    name: "returns empty array left",
    left: [],
    right: "fallback",
    expected: [],
  },
  {
    name: "returns the right operand for object left",
    left: { a: 1 },
    right: "second",
    expected: "second",
  },
  {
    name: "returns the right operand for NaN left",
    left: NaN,
    right: "fallback",
    expected: "fallback",
  },
  {
    name: "returns the right operand when both are truthy",
    left: "a",
    right: "b",
    expected: "b",
  },
  {
    name: "returns undefined right when left is truthy",
    left: true,
    right: undefined,
    expected: undefined,
  },
])("and $name", ({ left, right, expected }) => {
  assertResult(and(left, right), expected);
});

test("or returns the left truthy reference", () => {
  const left = { a: 1 };
  const right = { b: 2 };

  assertSame(or(left, right), left);
});

test("and returns the right truthy reference", () => {
  const right = { b: 2 };

  assertSame(and(true, right), right);
});

test("and returns the left falsy reference", () => {
  const left: unknown[] = [];

  assertSame(and(left, ["right"]), left);
});

test.each<TruthyCase>([
  { name: "negates true to false", value: true, expected: false },
  { name: "negates false to true", value: false, expected: true },
  { name: "negates null to true", value: null, expected: true },
  { name: "negates undefined to true", value: undefined, expected: true },
  { name: "negates zero to true", value: 0, expected: true },
  { name: "negates negative zero to true", value: -0, expected: true },
  { name: "negates empty string to true", value: "", expected: true },
  { name: "negates empty arrays to true", value: [], expected: true },
  { name: "negates empty objects to true", value: {}, expected: true },
  { name: "negates one to false", value: 1, expected: false },
  { name: "negates strings to false", value: "a", expected: false },
  { name: "negates non-empty arrays to false", value: [0], expected: false },
  {
    name: "negates non-empty objects to false",
    value: { a: 1 },
    expected: false,
  },
  { name: "negates NaN to false", value: NaN, expected: false },
])("not $name", ({ value, expected }) => {
  assertEquals(not(value), expected);
});

interface ComparisonCase {
  readonly name: string;
  readonly a: unknown;
  readonly b: unknown;
  readonly expected: {
    readonly less: boolean;
    readonly lessEqual: boolean;
    readonly greater: boolean;
    readonly greaterEqual: boolean;
  };
}

test.each<ComparisonCase>([
  {
    name: "orders increasing numbers",
    a: 1,
    b: 2,
    expected: {
      less: true,
      lessEqual: true,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "orders decreasing numbers",
    a: 2,
    b: 1,
    expected: {
      less: false,
      lessEqual: false,
      greater: true,
      greaterEqual: true,
    },
  },
  {
    name: "treats equal numbers as equal",
    a: 2,
    b: 2,
    expected: {
      less: false,
      lessEqual: true,
      greater: false,
      greaterEqual: true,
    },
  },
  {
    name: "treats zero and negative zero as equal",
    a: 0,
    b: -0,
    expected: {
      less: false,
      lessEqual: true,
      greater: false,
      greaterEqual: true,
    },
  },
  {
    name: "orders negative numbers",
    a: -2,
    b: -1,
    expected: {
      less: true,
      lessEqual: true,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "orders decimals",
    a: 1.5,
    b: 1.25,
    expected: {
      less: false,
      lessEqual: false,
      greater: true,
      greaterEqual: true,
    },
  },
  {
    name: "orders finite numbers below Infinity",
    a: 1,
    b: Infinity,
    expected: {
      less: true,
      lessEqual: true,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats NaN on the left as unordered",
    a: NaN,
    b: 1,
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats NaN on the right as unordered",
    a: 1,
    b: NaN,
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats NaN on both sides as unordered",
    a: NaN,
    b: NaN,
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "orders increasing strings",
    a: "a",
    b: "b",
    expected: {
      less: true,
      lessEqual: true,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "orders decreasing strings",
    a: "b",
    b: "a",
    expected: {
      less: false,
      lessEqual: false,
      greater: true,
      greaterEqual: true,
    },
  },
  {
    name: "treats equal strings as equal",
    a: "a",
    b: "a",
    expected: {
      less: false,
      lessEqual: true,
      greater: false,
      greaterEqual: true,
    },
  },
  {
    name: "orders uppercase before lowercase strings",
    a: "A",
    b: "a",
    expected: {
      less: true,
      lessEqual: true,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "orders empty string before non-empty string",
    a: "",
    b: "a",
    expected: {
      less: true,
      lessEqual: true,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats equal empty strings as equal",
    a: "",
    b: "",
    expected: {
      less: false,
      lessEqual: true,
      greater: false,
      greaterEqual: true,
    },
  },
  {
    name: "treats number and string as unordered",
    a: 1,
    b: "2",
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats string and number as unordered",
    a: "1",
    b: 2,
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats booleans as unordered",
    a: true,
    b: true,
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats nulls as unordered",
    a: null,
    b: null,
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats undefined values as unordered",
    a: undefined,
    b: undefined,
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats arrays as unordered",
    a: [1],
    b: [2],
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats objects as unordered",
    a: {},
    b: {},
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
  {
    name: "treats number and boolean as unordered",
    a: 0,
    b: false,
    expected: {
      less: false,
      lessEqual: false,
      greater: false,
      greaterEqual: false,
    },
  },
])("comparisons $name", ({ a, b, expected }) => {
  assertEquals(less(a, b), expected.less, "less");
  assertEquals(lessEqual(a, b), expected.lessEqual, "lessEqual");
  assertEquals(greater(a, b), expected.greater, "greater");
  assertEquals(greaterEqual(a, b), expected.greaterEqual, "greaterEqual");
});

interface ToListCase {
  readonly name: string;
  readonly input: unknown;
  readonly expected: unknown[];
  readonly sameReference: boolean;
}

const sampleArray = [1, 2];
const emptyArray: unknown[] = [];

test.each<ToListCase>([
  {
    name: "returns non-empty arrays as the same reference",
    input: sampleArray,
    expected: sampleArray,
    sameReference: true,
  },
  {
    name: "returns empty arrays as the same reference",
    input: emptyArray,
    expected: emptyArray,
    sameReference: true,
  },
  {
    name: "turns null into an empty array",
    input: null,
    expected: [],
    sameReference: false,
  },
  {
    name: "turns undefined into an empty array",
    input: undefined,
    expected: [],
    sameReference: false,
  },
  {
    name: "turns strings into an empty array",
    input: "not a list",
    expected: [],
    sameReference: false,
  },
  {
    name: "turns numbers into an empty array",
    input: 42,
    expected: [],
    sameReference: false,
  },
  {
    name: "turns booleans into an empty array",
    input: true,
    expected: [],
    sameReference: false,
  },
  {
    name: "turns array-like objects into an empty array",
    input: { 0: "a", length: 1 },
    expected: [],
    sameReference: false,
  },
])("toList $name", ({ input, expected, sameReference }) => {
  const result = toList(input);

  assertEquals(result, expected);

  if (sameReference) {
    assertSame(result, expected);
  }
});

interface EqualCase {
  readonly name: string;
  readonly a: unknown;
  readonly b: unknown;
  readonly expected: boolean;
}

test.each<EqualCase>([
  { name: "compares equal numbers", a: 1, b: 1, expected: true },
  { name: "compares integer and float numbers", a: 1, b: 1.0, expected: true },
  { name: "rejects different numbers", a: 1, b: 2, expected: false },
  {
    name: "treats negative zero and zero as equal",
    a: -0,
    b: 0,
    expected: true,
  },
  { name: "treats NaN as not equal to NaN", a: NaN, b: NaN, expected: false },
  {
    name: "compares equal Infinity values",
    a: Infinity,
    b: Infinity,
    expected: true,
  },
  { name: "compares equal strings", a: "a", b: "a", expected: true },
  { name: "rejects different strings", a: "a", b: "b", expected: false },
  { name: "compares equal booleans", a: true, b: true, expected: true },
  { name: "rejects different booleans", a: true, b: false, expected: false },
  { name: "rejects number and string", a: 1, b: "1", expected: false },
  { name: "rejects number and boolean", a: 0, b: false, expected: false },
  {
    name: "rejects empty string and boolean",
    a: "",
    b: false,
    expected: false,
  },
  {
    name: "rejects string true and boolean",
    a: "true",
    b: true,
    expected: false,
  },
  { name: "treats null as equal to null", a: null, b: null, expected: true },
  {
    name: "treats undefined as equal to undefined",
    a: undefined,
    b: undefined,
    expected: true,
  },
  {
    name: "rejects null and undefined",
    a: null,
    b: undefined,
    expected: false,
  },
  {
    name: "rejects undefined and null",
    a: undefined,
    b: null,
    expected: false,
  },
  { name: "rejects null and zero", a: null, b: 0, expected: false },
  { name: "rejects null and empty string", a: null, b: "", expected: false },
  { name: "rejects null and false", a: null, b: false, expected: false },
  {
    name: "rejects undefined and false",
    a: undefined,
    b: false,
    expected: false,
  },
  { name: "compares equal arrays", a: [1, 2], b: [1, 2], expected: true },
  {
    name: "rejects arrays in different order",
    a: [1, 2],
    b: [2, 1],
    expected: false,
  },
  {
    name: "rejects arrays of different lengths",
    a: [1, 2],
    b: [1],
    expected: false,
  },
  {
    name: "compares nested arrays",
    a: [[1], [2]],
    b: [[1], [2]],
    expected: true,
  },
  {
    name: "rejects different nested arrays",
    a: [[1], [2]],
    b: [[1], [3]],
    expected: false,
  },
  {
    name: "compares arrays containing null",
    a: [null],
    b: [null],
    expected: true,
  },
  {
    name: "compares arrays containing undefined",
    a: [undefined],
    b: [undefined],
    expected: true,
  },
  { name: "compares empty arrays", a: [], b: [], expected: true },
  { name: "rejects array and object", a: [1], b: { 0: 1 }, expected: false },
  { name: "rejects array and number", a: [], b: 0, expected: false },
  { name: "compares equal objects", a: { a: 1 }, b: { a: 1 }, expected: true },
  {
    name: "ignores object key order",
    a: { a: 1, b: 2 },
    b: { b: 2, a: 1 },
    expected: true,
  },
  {
    name: "rejects objects with different keys",
    a: { a: 1 },
    b: { a: 1, b: 2 },
    expected: false,
  },
  {
    name: "rejects objects with different values",
    a: { a: 1 },
    b: { a: 2 },
    expected: false,
  },
  {
    name: "compares nested objects",
    a: { a: { b: 1 } },
    b: { a: { b: 1 } },
    expected: true,
  },
  {
    name: "rejects different nested objects",
    a: { a: { b: 1 } },
    b: { a: { b: 2 } },
    expected: false,
  },
  { name: "compares empty objects", a: {}, b: {}, expected: true },
  { name: "rejects object and array", a: { 0: 1 }, b: [1], expected: false },
  {
    name: "compares objects with null values",
    a: { a: null },
    b: { a: null },
    expected: true,
  },
  {
    name: "compares objects with undefined values",
    a: { a: undefined },
    b: { a: undefined },
    expected: true,
  },
  {
    name: "treats objects with NaN as not equal",
    a: { a: NaN },
    b: { a: NaN },
    expected: false,
  },
  {
    name: "rejects object with undefined value and missing key",
    a: { a: undefined },
    b: {},
    expected: false,
  },
  { name: "rejects object and string", a: {}, b: "", expected: false },
])("equal $name", ({ a, b, expected }) => {
  assertEquals(equal(a, b), expected);
});

interface ConditionalCase {
  readonly name: string;
  readonly condition: unknown;
  readonly consequent: string;
  readonly alternate: string;
  readonly expected: string;
}

test.each<ConditionalCase>([
  {
    name: "picks the consequent for true",
    condition: true,
    consequent: "yes",
    alternate: "no",
    expected: "yes",
  },
  {
    name: "picks the alternate for false",
    condition: false,
    consequent: "yes",
    alternate: "no",
    expected: "no",
  },
  {
    name: "picks the alternate for null",
    condition: null,
    consequent: "yes",
    alternate: "no",
    expected: "no",
  },
  {
    name: "treats empty arrays as falsy",
    condition: [],
    consequent: "yes",
    alternate: "no",
    expected: "no",
  },
  {
    name: "treats empty objects as falsy",
    condition: {},
    consequent: "yes",
    alternate: "no",
    expected: "no",
  },
  {
    name: "picks the consequent for non-empty arrays",
    condition: ["x"],
    consequent: "yes",
    alternate: "no",
    expected: "yes",
  },
])("conditional $name", ({ condition, consequent, alternate, expected }) => {
  assertEquals(conditional(condition, consequent, alternate), expected);
});
