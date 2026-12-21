/**
 * Tests for the view transitions wrapper.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import { withViewTransition } from "../src/view-transitions.ts";

test.each([
  { name: "missing startViewTransition", documentValue: {} },
  {
    name: "null startViewTransition",
    documentValue: { startViewTransition: null },
  },
  {
    name: "string startViewTransition",
    documentValue: { startViewTransition: "yes" },
  },
  {
    name: "number startViewTransition",
    documentValue: { startViewTransition: 1 },
  },
])("withViewTransition falls back when $name", ({ documentValue }) => {
  (globalThis as unknown as Record<string, unknown>).document =
    documentValue as unknown as Document;

  let called = 0;
  withViewTransition(() => {
    called += 1;
  });

  assertEquals(called, 1);
});

test("withViewTransition delegates to startViewTransition when available", () => {
  let update: (() => void) | null = null;
  let startCalls = 0;

  (globalThis as unknown as Record<string, unknown>).document = {
    startViewTransition: (fn: () => void) => {
      startCalls += 1;
      update = fn;
    },
  } as unknown as Document;

  let called = 0;
  withViewTransition(() => {
    called += 1;
  });

  assertEquals(startCalls, 1);
  assertEquals(called, 0);
  assertEquals(update !== null, true);

  (update as unknown as () => void)();
  assertEquals(called, 1);
});
