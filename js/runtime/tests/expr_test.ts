/**
 * Tests for expression helpers.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
import {
  and,
  coalesce,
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

test("get reads nested paths", () => {
  const obj = { user: { name: "Ada", ids: [7, 8] } };

  assertEquals(get(obj, "user.name"), "Ada");
  assertEquals(get(obj, "user.ids.1"), 8);
  assertEquals(get(obj, "user.missing"), null);
  assertEquals(get(obj, "user.name.extra"), null);
});

test("get returns null for non-objects", () => {
  assertEquals(get("string", "length"), null);
  assertEquals(get(null, "anything"), null);
});

test("truthy matches insular semantics", () => {
  assertEquals(truthy(null), false);
  assertEquals(truthy(false), false);
  assertEquals(truthy(0), false);
  assertEquals(truthy(""), false);
  assertEquals(truthy([]), false);
  assertEquals(truthy({}), false);
  assertEquals(truthy(1), true);
  assertEquals(truthy("a"), true);
  assertEquals(truthy([1]), true);
  assertEquals(truthy({ a: 1 }), true);
});

test("coalesce only replaces null", () => {
  assertEquals(coalesce(null, "fallback"), "fallback");
  assertEquals(coalesce(undefined, "fallback"), undefined);
  assertEquals(coalesce(0, "fallback"), 0);
  assertEquals(coalesce("", "fallback"), "");
});

test("equal matches insular semantics", () => {
  assertEquals(equal(1, 1), true);
  assertEquals(equal(1, 2), false);
  assertEquals(equal(1, 1.0), true);
  assertEquals(equal("a", "a"), true);
  assertEquals(equal("a", "b"), false);
  assertEquals(equal(1, "1"), false);
  assertEquals(equal(null, null), true);
  assertEquals(equal([1, 2], [1, 2]), true);
  assertEquals(equal([1, 2], [2, 1]), false);
  assertEquals(equal({ a: 1 }, { a: 1 }), true);
});

test("or returns the first truthy operand", () => {
  assertEquals(or(true, false), true);
  assertEquals(or(false, true), true);
  assertEquals(or(0, "fallback"), "fallback");
  assertEquals(or("first", "second"), "first");
  assertEquals(or([], "fallback"), "fallback");
});

test("and returns the first falsy operand", () => {
  assertEquals(and(true, false), false);
  assertEquals(and(false, true), false);
  assertEquals(and(1, "second"), "second");
  assertEquals(and(0, "fallback"), 0);
  assertEquals(and([1], "second"), "second");
});

test("not negates insular truthiness", () => {
  assertEquals(not(true), false);
  assertEquals(not(false), true);
  assertEquals(not(null), true);
  assertEquals(not(0), true);
  assertEquals(not(1), false);
  assertEquals(not([]), true);
});

test("comparison helpers order numbers and strings", () => {
  assertEquals(less(1, 2), true);
  assertEquals(less(2, 1), false);
  assertEquals(lessEqual(2, 2), true);
  assertEquals(greater(2, 1), true);
  assertEquals(greaterEqual(1, 2), false);
  assertEquals(less("a", "b"), true);
  assertEquals(less(1, "2"), false);
});

test("toList coerces non-arrays to empty arrays", () => {
  assertEquals(toList([1, 2]), [1, 2]);
  assertEquals(toList(null), []);
  assertEquals(toList(undefined), []);
  assertEquals(toList("not a list"), []);
});
