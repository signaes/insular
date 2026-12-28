/**
 * Tests for the salt attribute action.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import {
  MockDocument,
  MockElement,
  MockEvent,
} from "../../runtime/tests/dom-mock.ts";
import { setAttr } from "../src/actions/set-attr.ts";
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

function makeFixture(
  doc: MockDocument,
  targetKind: "panel" | "self" | "document" | "multi",
): { trigger: MockElement; targets: MockElement[] } {
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);

  if (targetKind === "self") {
    return { trigger, targets: [trigger] };
  }

  if (targetKind === "document") {
    return { trigger, targets: [doc.body] };
  }

  if (targetKind === "multi") {
    const first = doc.createElement("div");
    first.setAttribute("id", "a");
    doc.body.appendChild(first);
    const second = doc.createElement("div");
    second.setAttribute("id", "b");
    doc.body.appendChild(second);
    return { trigger, targets: [first, second] };
  }

  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);
  return { trigger, targets: [panel] };
}

function clickEvent(target: MockElement): Event {
  const event = new MockEvent("click", { bubbles: true });
  event.currentTarget = target as unknown as EventTarget;
  return event as unknown as Event;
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

type SetCase = {
  name: string;
  targetKind: "panel" | "self" | "document" | "multi";
  args: unknown[];
  initial: string | null;
  expected: string | null;
};

const setCases: SetCase[] = [
  {
    name: "sets an attribute on a selector target",
    targetKind: "panel",
    args: ["#panel", "aria-expanded", "true"],
    initial: null,
    expected: "true",
  },
  {
    name: "overwrites an existing attribute value",
    targetKind: "panel",
    args: ["#panel", "aria-expanded", "true"],
    initial: "false",
    expected: "true",
  },
  {
    name: "sets an attribute on the self target",
    targetKind: "self",
    args: ["self", "aria-expanded", "true"],
    initial: null,
    expected: "true",
  },
  {
    name: "sets an attribute on the omitted target (trigger)",
    targetKind: "self",
    args: [undefined, "aria-expanded", "true"],
    initial: null,
    expected: "true",
  },
  {
    name: "sets an attribute on the document target",
    targetKind: "document",
    args: ["document", "data-theme", "dark"],
    initial: null,
    expected: "dark",
  },
  {
    name: "sets an attribute on every selector list target",
    targetKind: "multi",
    args: [["#a", "#b"], "aria-expanded", "true"],
    initial: null,
    expected: "true",
  },
];

test.each(setCases)("setAttr: $name", (testCase) => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, testCase.targetKind);

  for (const target of targets) {
    if (testCase.initial !== null) {
      target.setAttribute("aria-expanded", testCase.initial);
      target.setAttribute("data-theme", testCase.initial);
    }
  }

  setAttr(clickEvent(trigger), testCase.args);

  for (const target of targets) {
    const name = String(testCase.args[1]);
    assertEquals(target.getAttribute(name), testCase.expected, testCase.name);
  }
});

type ToggleCase = {
  name: string;
  initial: string | null;
  args: unknown[];
  expected: string | null;
  expectedPresent: boolean;
};

const toggleCases: ToggleCase[] = [
  {
    name: "toggle: absent attribute becomes the on value",
    initial: null,
    args: ["#panel", "aria-expanded", "true", "false"],
    expected: "true",
    expectedPresent: true,
  },
  {
    name: "toggle: on value becomes the off value",
    initial: "true",
    args: ["#panel", "aria-expanded", "true", "false"],
    expected: "false",
    expectedPresent: true,
  },
  {
    name: "toggle: off value becomes the on value",
    initial: "false",
    args: ["#panel", "aria-expanded", "true", "false"],
    expected: "true",
    expectedPresent: true,
  },
  {
    name: "toggle: unrelated current value becomes the on value",
    initial: "mixed",
    args: ["#panel", "aria-expanded", "true", "false"],
    expected: "true",
    expectedPresent: true,
  },
  {
    name: "toggle: empty off value removes the attribute",
    initial: "true",
    args: ["#panel", "aria-expanded", "true", ""],
    expected: null,
    expectedPresent: false,
  },
  {
    name: "toggle: removed attribute returns to the on value",
    initial: null,
    args: ["#panel", "aria-expanded", "true", ""],
    expected: "true",
    expectedPresent: true,
  },
];

test.each(toggleCases)("setAttr: $name", (testCase) => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, "panel");

  for (const target of targets) {
    if (testCase.initial !== null) {
      target.setAttribute("aria-expanded", testCase.initial);
    }
  }

  setAttr(clickEvent(trigger), testCase.args);

  for (const target of targets) {
    assertEquals(
      target.hasAttribute("aria-expanded"),
      testCase.expectedPresent,
      testCase.name,
    );
    assertEquals(
      target.getAttribute("aria-expanded"),
      testCase.expected,
      testCase.name,
    );
  }
});

test("setAttr toggles aria-expanded across clicks", () => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, "panel");
  const panel = targets[0];
  panel.setAttribute("aria-expanded", "false");

  const event = clickEvent(trigger);
  const args = ["#panel", "aria-expanded", "true", "false"];

  setAttr(event, args);
  assertEquals(panel.getAttribute("aria-expanded"), "true");

  setAttr(event, args);
  assertEquals(panel.getAttribute("aria-expanded"), "false");
});

test("setAttr sets an attribute on a scope target", () => {
  const doc = setup();
  const item = doc.createElement("div");
  item.setAttribute("class", "item");
  doc.body.appendChild(item);
  const trigger = doc.createElement("button");
  item.appendChild(trigger);

  setAttr(clickEvent(trigger), [
    { _salt_scope: { kind: "closest", selector: ".item" } },
    "aria-expanded",
    "true",
  ]);

  assertEquals(item.getAttribute("aria-expanded"), "true");
  assertEquals(trigger.hasAttribute("aria-expanded"), false);
});

test("setAttr scope target with no matching ancestor is a no-op", () => {
  const doc = setup();
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);

  setAttr(clickEvent(trigger), [
    { _salt_scope: { kind: "closest", selector: ".item" } },
    "aria-expanded",
    "true",
  ]);

  assertEquals(doc.body.hasAttribute("aria-expanded"), false);
});

test("setAttr missing selector target is a no-op", () => {
  const doc = setup();
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  panel.setAttribute("aria-expanded", "false");
  doc.body.appendChild(panel);
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);

  setAttr(clickEvent(trigger), [".missing", "aria-expanded", "true"]);

  assertEquals(panel.getAttribute("aria-expanded"), "false");
});

test("setAttr non-string attribute name logs an error and is a no-op", () => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, "panel");

  const { errors } = captureConsoleError(() => {
    setAttr(clickEvent(trigger), ["#panel", 42, "true"]);
  });

  assertEquals(targets[0].hasAttribute("aria-expanded"), false);
  assertEquals(errors.length, 1);
  assertEquals(errors[0].includes("set-attr"), true);
});

test("setAttr empty attribute name logs an error and is a no-op", () => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, "panel");

  const { errors } = captureConsoleError(() => {
    setAttr(clickEvent(trigger), ["#panel", "", "true"]);
  });

  assertEquals(targets[0].hasAttribute("aria-expanded"), false);
  assertEquals(errors.length, 1);
});

test("setAttr non-string value logs an error and is a no-op", () => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, "panel");

  const { errors } = captureConsoleError(() => {
    setAttr(clickEvent(trigger), ["#panel", "aria-expanded", true]);
  });

  assertEquals(targets[0].hasAttribute("aria-expanded"), false);
  assertEquals(errors.length, 1);
  assertEquals(errors[0].includes("set-attr"), true);
});

test("setAttr non-string toggle value logs an error and is a no-op", () => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, "panel");

  const { errors } = captureConsoleError(() => {
    setAttr(clickEvent(trigger), ["#panel", "aria-expanded", "true", false]);
  });

  assertEquals(targets[0].hasAttribute("aria-expanded"), false);
  assertEquals(errors.length, 1);
  assertEquals(errors[0].includes("set-attr"), true);
});
