/**
 * Tests for the view transitions wrapper.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import { withViewTransition } from "../src/view-transitions.ts";

test("withViewTransition calls update directly when API is missing", () => {
  (globalThis as unknown as Record<string, unknown>).document = {} as Document;

  let called = false;

  withViewTransition(() => {
    called = true;
  });

  assertEquals(called, true);
});

test("withViewTransition uses startViewTransition when available", () => {
  let update: (() => void) | null = null;

  (globalThis as unknown as Record<string, unknown>).document = {
    startViewTransition: (fn: () => void) => {
      update = fn;
    },
  } as unknown as Document;

  let called = false;
  withViewTransition(() => {
    called = true;
  });

  assertEquals(called, false);
  assertEquals(update !== null, true);
  (update as (() => void) | null)?.();
  assertEquals(called, true);
});
