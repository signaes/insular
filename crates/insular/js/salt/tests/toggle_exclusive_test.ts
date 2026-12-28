/**
 * Tests for the salt exclusive toggle action.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import {
  MockDocument,
  MockElement,
  MockEvent,
} from "../../runtime/tests/dom-mock.ts";
import { toggleExclusive } from "../src/actions/toggle-exclusive.ts";
import { resolveClosest } from "../src/scopes/closest.ts";

function setup(): MockDocument {
  const doc = new MockDocument();
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Element = MockElement;
  (globalThis as unknown as Record<string, unknown>).__insularScopeRegistry = {
    closest: resolveClosest,
  };
  return doc;
}

type GroupFixture = {
  doc: MockDocument;
  items: MockElement[];
  triggers: MockElement[];
};

function makeGroup(doc: MockDocument, count: number): GroupFixture {
  const group = doc.createElement("div");
  group.setAttribute("class", "accordion");
  doc.body.appendChild(group);

  const items: MockElement[] = [];
  const triggers: MockElement[] = [];

  for (let index = 0; index < count; index += 1) {
    const item = doc.createElement("div");
    item.setAttribute("id", `item-${index}`);
    item.setAttribute("class", "item");
    group.appendChild(item);

    const trigger = doc.createElement("button");
    trigger.setAttribute("id", `trigger-${index}`);
    item.appendChild(trigger);

    items.push(item);
    triggers.push(trigger);
  }

  return { doc, items, triggers };
}

function closestItem(): Record<string, unknown> {
  return { _salt_scope: { kind: "closest", selector: ".item" } };
}

function clickEvent(target: MockElement): Event {
  const event = new MockEvent("click", { bubbles: true });
  event.currentTarget = target as unknown as EventTarget;
  return event as unknown as Event;
}

function openIds(
  items: MockElement[],
  className = "item--open",
): Array<string | null> {
  return items
    .filter((item) => item.classList.contains(className))
    .map((item) => item.getAttribute("id"));
}

function captureConsoleError<T>(run: () => T): {
  result: T;
  errors: string[];
} {
  const errors: string[] = [];
  const original = console.error;

  console.error = (...args: unknown[]) => {
    errors.push(args.map(String).join(" "));
  };

  try {
    return { result: run(), errors };
  } finally {
    console.error = original;
  }
}

type ExclusiveCase = {
  name: string;
  initialOpen: number[];
  clicked: number;
  expectedOpen: number[];
};

const exclusiveCases: ExclusiveCase[] = [
  {
    name: "open: opens the closed item and closes every other member",
    initialOpen: [],
    clicked: 0,
    expectedOpen: [0],
  },
  {
    name: "switch: closes the open item and opens the clicked one",
    initialOpen: [0],
    clicked: 1,
    expectedOpen: [1],
  },
  {
    name: "close: clicking the open item closes it",
    initialOpen: [1],
    clicked: 1,
    expectedOpen: [],
  },
  {
    name: "single-open: opening closes multiple previously open members",
    initialOpen: [0, 1],
    clicked: 2,
    expectedOpen: [2],
  },
];

test.each(exclusiveCases)("toggleExclusive: $name", (testCase) => {
  const doc = setup();
  const { items, triggers } = makeGroup(doc, 3);

  for (const index of testCase.initialOpen) {
    items[index].classList.add("item--open");
  }

  toggleExclusive(clickEvent(triggers[testCase.clicked]), [
    ".accordion .item",
    closestItem(),
    "item--open",
  ]);

  assertEquals(
    openIds(items),
    testCase.expectedOpen.map((index) => `item-${index}`),
    testCase.name,
  );
});

test("toggleExclusive keeps at most one member open across clicks", () => {
  const doc = setup();
  const { items, triggers } = makeGroup(doc, 3);

  items[0].classList.add("item--open");
  items[1].classList.add("item--open");

  const sequence = [0, 1, 2, 2, 1, 0];

  for (const index of sequence) {
    toggleExclusive(clickEvent(triggers[index]), [
      ".accordion .item",
      closestItem(),
      "item--open",
    ]);

    assertEquals(
      openIds(items).length <= 1,
      true,
      `more than one member open after clicking item ${index}`,
    );
  }

  assertEquals(openIds(items), ["item-0"]);
});

test("toggleExclusive uses the scope closest item for each trigger", () => {
  const doc = setup();
  const { items, triggers } = makeGroup(doc, 2);

  toggleExclusive(clickEvent(triggers[0]), [
    ".accordion .item",
    closestItem(),
    "item--open",
  ]);
  assertEquals(openIds(items), ["item-0"]);

  toggleExclusive(clickEvent(triggers[1]), [
    ".accordion .item",
    closestItem(),
    "item--open",
  ]);
  assertEquals(openIds(items), ["item-1"]);
});

test("toggleExclusive closes members matched by a selector list", () => {
  const doc = setup();
  const first = doc.createElement("div");
  first.setAttribute("id", "first");
  first.setAttribute("class", "a open");
  doc.body.appendChild(first);
  const second = doc.createElement("div");
  second.setAttribute("id", "second");
  second.setAttribute("class", "b");
  doc.body.appendChild(second);
  const trigger = doc.createElement("button");
  second.appendChild(trigger);

  const closestSecond = { _salt_scope: { kind: "closest", selector: ".b" } };

  toggleExclusive(clickEvent(trigger), [[".a", ".b"], closestSecond, "open"]);

  assertEquals(first.classList.contains("open"), false);
  assertEquals(second.classList.contains("open"), true);

  toggleExclusive(clickEvent(trigger), [[".a", ".b"], closestSecond, "open"]);

  assertEquals(second.classList.contains("open"), false);
});

test("toggleExclusive missing item target is a no-op", () => {
  const doc = setup();
  const { items, triggers } = makeGroup(doc, 2);
  items[0].classList.add("item--open");

  toggleExclusive(clickEvent(triggers[0]), [
    ".accordion .item",
    ".missing",
    "item--open",
  ]);

  assertEquals(openIds(items), ["item-0"]);
});

test("toggleExclusive scope closest with no matching ancestor is a no-op", () => {
  const doc = setup();
  const { items } = makeGroup(doc, 2);
  const outside = doc.createElement("button");
  doc.body.appendChild(outside);
  items[0].classList.add("item--open");

  toggleExclusive(clickEvent(outside), [
    ".accordion .item",
    closestItem(),
    "item--open",
  ]);

  assertEquals(openIds(items), ["item-0"]);
});

test("toggleExclusive empty group still toggles the item", () => {
  const doc = setup();
  const { items, triggers } = makeGroup(doc, 2);

  toggleExclusive(clickEvent(triggers[1]), [
    ".missing",
    closestItem(),
    "item--open",
  ]);

  assertEquals(openIds(items), ["item-1"]);
});

test("toggleExclusive non-string class name logs an error and is a no-op", () => {
  const doc = setup();
  const { items, triggers } = makeGroup(doc, 2);

  const { errors } = captureConsoleError(() => {
    toggleExclusive(clickEvent(triggers[0]), [
      ".accordion .item",
      closestItem(),
      42,
    ]);
  });

  assertEquals(openIds(items), []);
  assertEquals(errors.length, 1);
  assertEquals(errors[0].includes("toggle-exclusive"), true);
});

test("toggleExclusive empty class name logs an error and is a no-op", () => {
  const doc = setup();
  const { items, triggers } = makeGroup(doc, 2);

  const { errors } = captureConsoleError(() => {
    toggleExclusive(clickEvent(triggers[0]), [
      ".accordion .item",
      closestItem(),
      "",
    ]);
  });

  assertEquals(openIds(items), []);
  assertEquals(errors.length, 1);
});

test("toggleExclusive non-string group selector logs and still toggles item", () => {
  const doc = setup();
  const { items, triggers } = makeGroup(doc, 2);

  const { errors } = captureConsoleError(() => {
    toggleExclusive(clickEvent(triggers[0]), [42, closestItem(), "item--open"]);
  });

  assertEquals(openIds(items), ["item-0"]);
  assertEquals(errors.length, 1);
  assertEquals(errors[0].includes("target selector must be a string"), true);
});
