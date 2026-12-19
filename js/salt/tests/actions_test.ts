/**
 * Tests for salt client-only actions.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import {
  MockCustomEvent,
  MockDocument,
  MockElement,
  MockEvent,
} from "../../runtime/tests/dom-mock.ts";
import { addClass } from "../src/actions/add-class.ts";
import { hide } from "../src/actions/hide.ts";
import { removeClass } from "../src/actions/remove-class.ts";
import { send } from "../src/actions/send.ts";
import { show } from "../src/actions/show.ts";
import { toggle } from "../src/actions/toggle.ts";

type TargetKind = "panel" | "self" | "document" | "multi";

function setup(): MockDocument {
  const doc = new MockDocument();
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Element = MockElement;
  (globalThis as unknown as Record<string, unknown>).Event = MockEvent;
  (globalThis as unknown as Record<string, unknown>).CustomEvent =
    MockCustomEvent;
  return doc;
}

function makeFixture(
  doc: MockDocument,
  targetKind: TargetKind,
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

type ToggleCase = {
  name: string;
  targetKind: TargetKind;
  args: unknown[];
  initial: string;
  expected: string;
};

const toggleCases: ToggleCase[] = [
  {
    name: "adds a class to a selector target",
    targetKind: "panel",
    args: ["#panel", "open"],
    initial: "",
    expected: "open",
  },
  {
    name: "removes an existing class from a selector target",
    targetKind: "panel",
    args: ["#panel", "open"],
    initial: "open",
    expected: "",
  },
  {
    name: "toggles self target",
    targetKind: "self",
    args: ["self", "active"],
    initial: "",
    expected: "active",
  },
  {
    name: "toggles omitted target on the trigger",
    targetKind: "self",
    args: [undefined, "active"],
    initial: "",
    expected: "active",
  },
  {
    name: "toggles document target",
    targetKind: "document",
    args: ["document", "body-on"],
    initial: "",
    expected: "body-on",
  },
  {
    name: "toggles all targets in a selector array",
    targetKind: "multi",
    args: [["#a", "#b"], "on"],
    initial: "",
    expected: "on",
  },
  {
    name: "unknown selector is a no-op",
    targetKind: "panel",
    args: [".missing", "open"],
    initial: "keep",
    expected: "keep",
  },
];

test.each(toggleCases)("toggle: $name", (testCase) => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, testCase.targetKind);

  for (const target of targets) {
    target.setAttribute("class", testCase.initial);
  }

  toggle(clickEvent(trigger), testCase.args);

  for (const target of targets) {
    assertEquals(target.className, testCase.expected, testCase.name);
  }
});

type VisibilityCase = {
  name: string;
  action: (event: Event, args: unknown[]) => void;
  targetKind: TargetKind;
  args: unknown[];
  initialHidden: boolean;
  expectedHidden: boolean;
};

const visibilityCases: VisibilityCase[] = [
  {
    name: "show removes hidden from selector target",
    action: show,
    targetKind: "panel",
    args: ["#panel"],
    initialHidden: true,
    expectedHidden: false,
  },
  {
    name: "show leaves visible target visible",
    action: show,
    targetKind: "panel",
    args: ["#panel"],
    initialHidden: false,
    expectedHidden: false,
  },
  {
    name: "hide sets hidden on selector target",
    action: hide,
    targetKind: "panel",
    args: ["#panel"],
    initialHidden: false,
    expectedHidden: true,
  },
  {
    name: "hide keeps hidden target hidden",
    action: hide,
    targetKind: "panel",
    args: ["#panel"],
    initialHidden: true,
    expectedHidden: true,
  },
  {
    name: "show self target",
    action: show,
    targetKind: "self",
    args: ["self"],
    initialHidden: true,
    expectedHidden: false,
  },
  {
    name: "hide omitted target uses the trigger",
    action: hide,
    targetKind: "self",
    args: [],
    initialHidden: false,
    expectedHidden: true,
  },
  {
    name: "hide document target",
    action: hide,
    targetKind: "document",
    args: ["document"],
    initialHidden: false,
    expectedHidden: true,
  },
  {
    name: "show selector array",
    action: show,
    targetKind: "multi",
    args: [["#a", "#b"]],
    initialHidden: true,
    expectedHidden: false,
  },
  {
    name: "unknown selector is a no-op",
    action: hide,
    targetKind: "panel",
    args: [".missing"],
    initialHidden: false,
    expectedHidden: false,
  },
];

test.each(visibilityCases)("$name", (testCase) => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, testCase.targetKind);

  for (const target of targets) {
    if (testCase.initialHidden) {
      target.setAttribute("hidden", "");
    }
  }

  testCase.action(clickEvent(trigger), testCase.args);

  for (const target of targets) {
    assertEquals(
      target.hasAttribute("hidden"),
      testCase.expectedHidden,
      testCase.name,
    );
  }
});

type ClassCase = {
  name: string;
  action: (event: Event, args: unknown[]) => void;
  targetKind: TargetKind;
  args: unknown[];
  initial: string;
  expected: string;
};

const classCases: ClassCase[] = [
  {
    name: "addClass adds a class to a selector target",
    action: addClass,
    targetKind: "panel",
    args: ["#panel", "active"],
    initial: "",
    expected: "active",
  },
  {
    name: "addClass preserves existing classes",
    action: addClass,
    targetKind: "panel",
    args: ["#panel", "active"],
    initial: "box",
    expected: "box active",
  },
  {
    name: "addClass is idempotent",
    action: addClass,
    targetKind: "panel",
    args: ["#panel", "active"],
    initial: "active",
    expected: "active",
  },
  {
    name: "addClass applies to selector array",
    action: addClass,
    targetKind: "multi",
    args: [["#a", "#b"], "on"],
    initial: "",
    expected: "on",
  },
  {
    name: "addClass applies to self",
    action: addClass,
    targetKind: "self",
    args: ["self", "on"],
    initial: "",
    expected: "on",
  },
  {
    name: "addClass applies to document",
    action: addClass,
    targetKind: "document",
    args: ["document", "on"],
    initial: "",
    expected: "on",
  },
  {
    name: "removeClass removes a class from a selector target",
    action: removeClass,
    targetKind: "panel",
    args: ["#panel", "active"],
    initial: "box active",
    expected: "box",
  },
  {
    name: "removeClass leaves missing class unchanged",
    action: removeClass,
    targetKind: "panel",
    args: ["#panel", "active"],
    initial: "box",
    expected: "box",
  },
  {
    name: "removeClass applies to selector array",
    action: removeClass,
    targetKind: "multi",
    args: [["#a", "#b"], "on"],
    initial: "on",
    expected: "",
  },
  {
    name: "removeClass applies to self",
    action: removeClass,
    targetKind: "self",
    args: ["self", "on"],
    initial: "on",
    expected: "",
  },
  {
    name: "removeClass applies to document",
    action: removeClass,
    targetKind: "document",
    args: ["document", "on"],
    initial: "on",
    expected: "",
  },
  {
    name: "unknown selector is a no-op",
    action: addClass,
    targetKind: "panel",
    args: [".missing", "active"],
    initial: "keep",
    expected: "keep",
  },
];

test.each(classCases)("$name", (testCase) => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, testCase.targetKind);

  for (const target of targets) {
    target.setAttribute("class", testCase.initial);
  }

  testCase.action(clickEvent(trigger), testCase.args);

  for (const target of targets) {
    assertEquals(target.className, testCase.expected, testCase.name);
  }
});

type SendCase = {
  name: string;
  targetKind: TargetKind;
  args: unknown[];
  expectedDetail: unknown;
};

const sendCases: SendCase[] = [
  {
    name: "selector target receives kind and payload",
    targetKind: "panel",
    args: ["#panel", "save", "draft", 2],
    expectedDetail: { kind: "save", payload: ["draft", 2] },
  },
  {
    name: "no payload sends an empty payload array",
    targetKind: "panel",
    args: ["#panel", "ping"],
    expectedDetail: { kind: "ping", payload: [] },
  },
  {
    name: "self target receives the event",
    targetKind: "self",
    args: ["self", "close"],
    expectedDetail: { kind: "close", payload: [] },
  },
  {
    name: "omitted target uses the trigger",
    targetKind: "self",
    args: [undefined, "refresh"],
    expectedDetail: { kind: "refresh", payload: [] },
  },
  {
    name: "document target receives the event",
    targetKind: "document",
    args: ["document", "reload"],
    expectedDetail: { kind: "reload", payload: [] },
  },
  {
    name: "selector array targets receive the event",
    targetKind: "multi",
    args: [["#a", "#b"], "notify", "x"],
    expectedDetail: { kind: "notify", payload: ["x"] },
  },
];

test.each(sendCases)("send: $name", (testCase) => {
  const doc = setup();
  const { trigger, targets } = makeFixture(doc, testCase.targetKind);

  const received: Array<{ detail: unknown; bubbles: boolean }> = [];
  for (const target of targets) {
    target.addEventListener("insular:message", (event) => {
      const custom = event as unknown as MockCustomEvent;
      received.push({ detail: custom.detail, bubbles: custom.bubbles });
    });
  }

  send(clickEvent(trigger), testCase.args);

  assertEquals(
    received,
    targets.map(() => ({
      detail: testCase.expectedDetail,
      bubbles: true,
    })),
    testCase.name,
  );
});

test("send deduplicates overlapping selectors", () => {
  const doc = setup();
  const a = doc.createElement("div");
  a.setAttribute("class", "a target");
  doc.body.appendChild(a);
  const b = doc.createElement("div");
  b.setAttribute("class", "b target");
  doc.body.appendChild(b);
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);

  let aCount = 0;
  let bCount = 0;
  a.addEventListener("insular:message", () => {
    aCount += 1;
  });
  b.addEventListener("insular:message", () => {
    bCount += 1;
  });

  send(clickEvent(trigger), [[".a", ".target"], "ping"]);

  assertEquals(aCount, 1);
  assertEquals(bCount, 1);
});
