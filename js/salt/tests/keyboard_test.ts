/**
 * Tests for salt keyboard event filter matching.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import { MockEvent } from "../../runtime/tests/dom-mock.ts";
import { matches } from "../src/filters/keyboard.ts";

type KeyboardModifiers = {
  ctrlKey?: boolean;
  altKey?: boolean;
  shiftKey?: boolean;
  metaKey?: boolean;
};

function keyEvent(
  type: string,
  key: string,
  modifiers: KeyboardModifiers = {},
): Event {
  const event = new MockEvent(type);
  Object.assign(event, { key }, modifiers);
  return event as unknown as Event;
}

type KeyboardCase = {
  name: string;
  type: string;
  key: string;
  modifiers?: KeyboardModifiers;
  filters: string[];
  expected: boolean;
};

const keyboardCases: KeyboardCase[] = [
  {
    name: "esc alias matches Escape",
    type: "keydown",
    key: "Escape",
    filters: ["esc"],
    expected: true,
  },
  {
    name: "enter alias matches Enter",
    type: "keydown",
    key: "Enter",
    filters: ["enter"],
    expected: true,
  },
  {
    name: "space alias matches space key",
    type: "keydown",
    key: " ",
    filters: ["space"],
    expected: true,
  },
  {
    name: "tab alias matches Tab",
    type: "keydown",
    key: "Tab",
    filters: ["tab"],
    expected: true,
  },
  {
    name: "up alias matches ArrowUp",
    type: "keydown",
    key: "ArrowUp",
    filters: ["up"],
    expected: true,
  },
  {
    name: "down alias matches ArrowDown",
    type: "keydown",
    key: "ArrowDown",
    filters: ["down"],
    expected: true,
  },
  {
    name: "left alias matches ArrowLeft",
    type: "keydown",
    key: "ArrowLeft",
    filters: ["left"],
    expected: true,
  },
  {
    name: "right alias matches ArrowRight",
    type: "keydown",
    key: "ArrowRight",
    filters: ["right"],
    expected: true,
  },
  {
    name: "backspace alias matches Backspace",
    type: "keydown",
    key: "Backspace",
    filters: ["backspace"],
    expected: true,
  },
  {
    name: "del alias matches Delete",
    type: "keydown",
    key: "Delete",
    filters: ["del"],
    expected: true,
  },
  {
    name: "literal key matches itself",
    type: "keydown",
    key: "a",
    filters: ["a"],
    expected: true,
  },
  {
    name: "literal key is case insensitive",
    type: "keydown",
    key: "A",
    filters: ["a"],
    expected: true,
  },
  {
    name: "literal filter is case insensitive",
    type: "keydown",
    key: "a",
    filters: ["A"],
    expected: true,
  },
  {
    name: "named key matches lowercase literal",
    type: "keydown",
    key: "Escape",
    filters: ["escape"],
    expected: true,
  },
  {
    name: "function key matches lowercase literal",
    type: "keydown",
    key: "F1",
    filters: ["f1"],
    expected: true,
  },
  {
    name: "ctrl modifier matches",
    type: "keydown",
    key: "a",
    modifiers: { ctrlKey: true },
    filters: ["ctrl"],
    expected: true,
  },
  {
    name: "alt modifier matches",
    type: "keydown",
    key: "a",
    modifiers: { altKey: true },
    filters: ["alt"],
    expected: true,
  },
  {
    name: "shift modifier matches",
    type: "keydown",
    key: "a",
    modifiers: { shiftKey: true },
    filters: ["shift"],
    expected: true,
  },
  {
    name: "meta modifier matches",
    type: "keydown",
    key: "a",
    modifiers: { metaKey: true },
    filters: ["meta"],
    expected: true,
  },
  {
    name: "combined modifiers and key match",
    type: "keydown",
    key: "Enter",
    modifiers: { ctrlKey: true, shiftKey: true },
    filters: ["ctrl", "shift", "enter"],
    expected: true,
  },
  {
    name: "filter order does not matter",
    type: "keydown",
    key: "x",
    modifiers: { metaKey: true, altKey: true },
    filters: ["x", "alt", "meta"],
    expected: true,
  },
  {
    name: "empty filters match keyboard events",
    type: "keydown",
    key: "a",
    filters: [],
    expected: true,
  },
  {
    name: "keyup events are keyboard events",
    type: "keyup",
    key: "Enter",
    filters: ["enter"],
    expected: true,
  },
  {
    name: "keypress events are keyboard events",
    type: "keypress",
    key: " ",
    filters: ["space"],
    expected: true,
  },
  {
    name: "key event type prefix is enough",
    type: "key",
    key: "a",
    filters: ["a"],
    expected: true,
  },
  {
    name: "non-keyboard event never matches",
    type: "click",
    key: "Escape",
    filters: ["esc"],
    expected: false,
  },
  {
    name: "non-keyboard event never matches empty filters",
    type: "click",
    key: "a",
    filters: [],
    expected: false,
  },
  {
    name: "input event never matches",
    type: "input",
    key: "a",
    filters: ["a"],
    expected: false,
  },
  {
    name: "wrong key fails",
    type: "keydown",
    key: "Escape",
    filters: ["enter"],
    expected: false,
  },
  {
    name: "wrong literal key fails",
    type: "keydown",
    key: "a",
    filters: ["b"],
    expected: false,
  },
  {
    name: "missing ctrl fails",
    type: "keydown",
    key: "a",
    filters: ["ctrl"],
    expected: false,
  },
  {
    name: "missing alt fails",
    type: "keydown",
    key: "a",
    filters: ["alt"],
    expected: false,
  },
  {
    name: "missing shift fails",
    type: "keydown",
    key: "a",
    filters: ["shift"],
    expected: false,
  },
  {
    name: "missing meta fails",
    type: "keydown",
    key: "a",
    filters: ["meta"],
    expected: false,
  },
  {
    name: "one missing modifier fails combination",
    type: "keydown",
    key: "Enter",
    modifiers: { ctrlKey: true },
    filters: ["ctrl", "shift", "enter"],
    expected: false,
  },
  {
    name: "unknown modifier fails for ordinary key",
    type: "keydown",
    key: "a",
    filters: ["hyper"],
    expected: false,
  },
  {
    name: "uppercase alias is not recognized",
    type: "keydown",
    key: "Escape",
    filters: ["ESC"],
    expected: false,
  },
  {
    name: "modifier names are case sensitive",
    type: "keydown",
    key: "s",
    modifiers: { ctrlKey: true },
    filters: ["Ctrl", "s"],
    expected: false,
  },
];

test.each(keyboardCases)("matches: $name", (testCase) => {
  const event = keyEvent(testCase.type, testCase.key, testCase.modifiers ?? {});

  assertEquals(
    matches(event, testCase.filters),
    testCase.expected,
    testCase.name,
  );
});
