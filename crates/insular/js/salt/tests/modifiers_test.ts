/**
 * Tests for salt event modifiers.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import { MockEvent } from "../../runtime/tests/dom-mock.ts";
import { preventDefault } from "../src/modifiers/prevent-default.ts";
import { stopImmediatePropagation } from "../src/modifiers/stop-immediate-propagation.ts";
import { stopPropagation } from "../src/modifiers/stop-propagation.ts";

type ModifierCase = {
  name: string;
  modifier: (event: Event) => void;
  expected: {
    defaultPrevented: boolean;
    stopped: boolean;
    stoppedImmediate: boolean;
  };
};

const modifierCases: ModifierCase[] = [
  {
    name: "preventDefault marks the event default prevented",
    modifier: preventDefault,
    expected: {
      defaultPrevented: true,
      stopped: false,
      stoppedImmediate: false,
    },
  },
  {
    name: "stopPropagation marks the event stopped",
    modifier: stopPropagation,
    expected: {
      defaultPrevented: false,
      stopped: true,
      stoppedImmediate: false,
    },
  },
  {
    name: "stopImmediatePropagation marks immediate propagation stopped",
    modifier: stopImmediatePropagation,
    expected: {
      defaultPrevented: false,
      stopped: false,
      stoppedImmediate: true,
    },
  },
];

test.each(modifierCases)("$name", ({ modifier, expected }) => {
  const event = new MockEvent("click", { cancelable: true });
  modifier(event as unknown as Event);

  assertEquals(
    {
      defaultPrevented: event.defaultPrevented,
      stopped: event.stopped,
      stoppedImmediate: event.stoppedImmediate,
    },
    expected,
  );
});
