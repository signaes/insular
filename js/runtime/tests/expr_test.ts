/**
 * Tests for expression helpers.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
import { coalesce, equal, get, truthy } from "../src/expr.ts";

Deno.test("get reads nested paths", () => {
  const obj = { user: { name: "Ada", ids: [7, 8] } };

  assertEquals(get(obj, "user.name"), "Ada");
  assertEquals(get(obj, "user.ids.1"), 8);
  assertEquals(get(obj, "user.missing"), null);
  assertEquals(get(obj, "user.name.extra"), null);
});

Deno.test("get returns null for non-objects", () => {
  assertEquals(get("string", "length"), null);
  assertEquals(get(null, "anything"), null);
});

Deno.test("truthy matches insular semantics", () => {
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

Deno.test("coalesce only replaces null", () => {
  assertEquals(coalesce(null, "fallback"), "fallback");
  assertEquals(coalesce(undefined, "fallback"), undefined);
  assertEquals(coalesce(0, "fallback"), 0);
  assertEquals(coalesce("", "fallback"), "");
});

Deno.test("equal matches insular semantics", () => {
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
