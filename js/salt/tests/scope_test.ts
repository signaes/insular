/**
 * Tests for salt scope target resolution.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import {
  MockDocument,
  MockElement,
  MockEvent,
} from "../../runtime/tests/dom-mock.ts";
import { resolveTargets } from "../src/targets.ts";
import * as children from "../src/scopes/children.ts";
import * as closest from "../src/scopes/closest.ts";
import * as parent from "../src/scopes/parent.ts";
import * as siblings from "../src/scopes/siblings.ts";

function setup(): MockDocument {
  const doc = new MockDocument();
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Element = MockElement;
  return doc;
}

function registerScopes(): void {
  (globalThis as unknown as Record<string, unknown>).__insularScopeRegistry = {
    parent: parent.resolveParent,
    closest: closest.resolveClosest,
    children: children.resolveChildren,
    siblings: siblings.resolveSiblings,
  };
}

type Fixture = {
  doc: MockDocument;
  elements: Record<string, MockElement>;
};

function makeFixture(): Fixture {
  const doc = setup();
  doc.body.setAttribute("id", "body");

  const root = doc.createElement("div");
  root.setAttribute("id", "root");
  root.setAttribute("class", "root");
  doc.body.appendChild(root);

  const menu = doc.createElement("div");
  menu.setAttribute("id", "menu");
  menu.setAttribute("class", "menu");
  root.appendChild(menu);

  const trigger = doc.createElement("button");
  trigger.setAttribute("id", "trigger");
  trigger.setAttribute("class", "trigger");
  menu.appendChild(trigger);

  const sib1 = doc.createElement("span");
  sib1.setAttribute("id", "sib1");
  sib1.setAttribute("class", "item");
  menu.appendChild(sib1);

  const sib2 = doc.createElement("span");
  sib2.setAttribute("id", "sib2");
  sib2.setAttribute("class", "other");
  menu.appendChild(sib2);

  const nested = doc.createElement("div");
  nested.setAttribute("id", "nested");
  menu.appendChild(nested);

  const deep = doc.createElement("span");
  deep.setAttribute("id", "deep");
  deep.setAttribute("class", "item");
  nested.appendChild(deep);

  menu.appendChild(doc.createTextNode("ignored text"));

  const aside = doc.createElement("div");
  aside.setAttribute("id", "aside");
  root.appendChild(aside);

  const detached = doc.createElement("div");
  detached.setAttribute("id", "detached");
  detached.setAttribute("class", "detached");

  return {
    doc,
    elements: {
      body: doc.body,
      root,
      menu,
      trigger,
      sib1,
      sib2,
      nested,
      deep,
      aside,
      detached,
    },
  };
}

type Resolver = (selector: string | undefined, event: Event) => Element[];

type EventTargetKind =
  | "trigger"
  | "menu"
  | "root"
  | "nested"
  | "deep"
  | "detached"
  | "nonElement";

type ResolverCase = {
  name: string;
  resolver: Resolver;
  targetKind: EventTargetKind;
  selector?: string;
  expectedIds: string[];
};

function makeEvent(fixture: Fixture, targetKind: EventTargetKind): Event {
  const event = new MockEvent("click", { bubbles: true });

  if (targetKind === "nonElement") {
    event.currentTarget = fixture.doc as unknown as EventTarget;
    return event as unknown as Event;
  }

  event.currentTarget = fixture.elements[targetKind] as unknown as EventTarget;
  return event as unknown as Event;
}

const parentCases: ResolverCase[] = [
  {
    name: "direct parent without selector",
    resolver: parent.resolveParent,
    targetKind: "trigger",
    expectedIds: ["menu"],
  },
  {
    name: "empty selector behaves like no selector",
    resolver: parent.resolveParent,
    targetKind: "trigger",
    selector: "",
    expectedIds: ["menu"],
  },
  {
    name: "selector walks up to ancestor",
    resolver: parent.resolveParent,
    targetKind: "trigger",
    selector: ".root",
    expectedIds: ["root"],
  },
  {
    name: "selector matching trigger is ignored",
    resolver: parent.resolveParent,
    targetKind: "trigger",
    selector: ".trigger",
    expectedIds: [],
  },
  {
    name: "selector matching id ancestor",
    resolver: parent.resolveParent,
    targetKind: "trigger",
    selector: "#menu",
    expectedIds: ["menu"],
  },
  {
    name: "selector with no matching ancestor",
    resolver: parent.resolveParent,
    targetKind: "trigger",
    selector: ".missing",
    expectedIds: [],
  },
  {
    name: "parent of menu is root",
    resolver: parent.resolveParent,
    targetKind: "menu",
    expectedIds: ["root"],
  },
  {
    name: "parent of root is body",
    resolver: parent.resolveParent,
    targetKind: "root",
    expectedIds: ["body"],
  },
  {
    name: "detached element has no parent",
    resolver: parent.resolveParent,
    targetKind: "detached",
    expectedIds: [],
  },
  {
    name: "non-element current target is empty",
    resolver: parent.resolveParent,
    targetKind: "nonElement",
    expectedIds: [],
  },
];

const childrenCases: ResolverCase[] = [
  {
    name: "all direct children without selector",
    resolver: children.resolveChildren,
    targetKind: "menu",
    expectedIds: ["trigger", "sib1", "sib2", "nested"],
  },
  {
    name: "empty selector behaves like no selector",
    resolver: children.resolveChildren,
    targetKind: "menu",
    selector: "",
    expectedIds: ["trigger", "sib1", "sib2", "nested"],
  },
  {
    name: "selector filters direct children only",
    resolver: children.resolveChildren,
    targetKind: "menu",
    selector: ".item",
    expectedIds: ["sib1"],
  },
  {
    name: "selector with no matching child",
    resolver: children.resolveChildren,
    targetKind: "menu",
    selector: ".missing",
    expectedIds: [],
  },
  {
    name: "nested element returns its own children",
    resolver: children.resolveChildren,
    targetKind: "nested",
    selector: ".item",
    expectedIds: ["deep"],
  },
  {
    name: "element with no children is empty",
    resolver: children.resolveChildren,
    targetKind: "trigger",
    expectedIds: [],
  },
  {
    name: "non-element current target is empty",
    resolver: children.resolveChildren,
    targetKind: "nonElement",
    expectedIds: [],
  },
];

const siblingsCases: ResolverCase[] = [
  {
    name: "all siblings without selector",
    resolver: siblings.resolveSiblings,
    targetKind: "trigger",
    expectedIds: ["sib1", "sib2", "nested"],
  },
  {
    name: "empty selector behaves like no selector",
    resolver: siblings.resolveSiblings,
    targetKind: "trigger",
    selector: "",
    expectedIds: ["sib1", "sib2", "nested"],
  },
  {
    name: "selector filters siblings",
    resolver: siblings.resolveSiblings,
    targetKind: "trigger",
    selector: ".item",
    expectedIds: ["sib1"],
  },
  {
    name: "nested child is not a sibling",
    resolver: siblings.resolveSiblings,
    targetKind: "trigger",
    selector: ".missing",
    expectedIds: [],
  },
  {
    name: "only child has no siblings",
    resolver: siblings.resolveSiblings,
    targetKind: "deep",
    expectedIds: [],
  },
  {
    name: "detached element has no siblings",
    resolver: siblings.resolveSiblings,
    targetKind: "detached",
    expectedIds: [],
  },
  {
    name: "non-element current target is empty",
    resolver: siblings.resolveSiblings,
    targetKind: "nonElement",
    expectedIds: [],
  },
];

const closestCases: ResolverCase[] = [
  {
    name: "without selector returns the trigger",
    resolver: closest.resolveClosest,
    targetKind: "trigger",
    expectedIds: ["trigger"],
  },
  {
    name: "empty selector returns the trigger",
    resolver: closest.resolveClosest,
    targetKind: "trigger",
    selector: "",
    expectedIds: ["trigger"],
  },
  {
    name: "selector matching trigger returns trigger",
    resolver: closest.resolveClosest,
    targetKind: "trigger",
    selector: ".trigger",
    expectedIds: ["trigger"],
  },
  {
    name: "selector matching ancestor returns closest ancestor",
    resolver: closest.resolveClosest,
    targetKind: "trigger",
    selector: ".menu",
    expectedIds: ["menu"],
  },
  {
    name: "selector matching higher ancestor",
    resolver: closest.resolveClosest,
    targetKind: "trigger",
    selector: ".root",
    expectedIds: ["root"],
  },
  {
    name: "selector with no matching ancestor",
    resolver: closest.resolveClosest,
    targetKind: "trigger",
    selector: ".missing",
    expectedIds: [],
  },
  {
    name: "detached trigger can match itself",
    resolver: closest.resolveClosest,
    targetKind: "detached",
    selector: ".detached",
    expectedIds: ["detached"],
  },
  {
    name: "nested trigger finds ancestor",
    resolver: closest.resolveClosest,
    targetKind: "deep",
    selector: ".menu",
    expectedIds: ["menu"],
  },
  {
    name: "non-element current target is empty",
    resolver: closest.resolveClosest,
    targetKind: "nonElement",
    expectedIds: [],
  },
];

test.each([
  ...parentCases,
  ...childrenCases,
  ...siblingsCases,
  ...closestCases,
])("$name", (testCase) => {
  const fixture = makeFixture();
  const event = makeEvent(fixture, testCase.targetKind);

  const result = testCase.resolver(testCase.selector, event);

  assertEquals(
    result.map((el) => el.getAttribute("id")),
    testCase.expectedIds,
    testCase.name,
  );
});

function scopeTarget(kind: string, selector?: string): unknown {
  return {
    _salt_scope: {
      kind,
      selector,
    },
  };
}

test.each([
  {
    name: "parent scope without selector",
    kind: "parent",
    selector: undefined,
    targetKind: "trigger" as EventTargetKind,
    expectedIds: ["menu"],
  },
  {
    name: "parent scope with selector",
    kind: "parent",
    selector: ".root",
    targetKind: "trigger" as EventTargetKind,
    expectedIds: ["root"],
  },
  {
    name: "closest scope without selector",
    kind: "closest",
    selector: undefined,
    targetKind: "trigger" as EventTargetKind,
    expectedIds: ["trigger"],
  },
  {
    name: "closest scope with selector",
    kind: "closest",
    selector: ".menu",
    targetKind: "trigger" as EventTargetKind,
    expectedIds: ["menu"],
  },
  {
    name: "children scope without selector",
    kind: "children",
    selector: undefined,
    targetKind: "menu" as EventTargetKind,
    expectedIds: ["trigger", "sib1", "sib2", "nested"],
  },
  {
    name: "children scope with selector",
    kind: "children",
    selector: ".item",
    targetKind: "menu" as EventTargetKind,
    expectedIds: ["sib1"],
  },
  {
    name: "siblings scope without selector",
    kind: "siblings",
    selector: undefined,
    targetKind: "trigger" as EventTargetKind,
    expectedIds: ["sib1", "sib2", "nested"],
  },
  {
    name: "siblings scope with selector",
    kind: "siblings",
    selector: ".item",
    targetKind: "trigger" as EventTargetKind,
    expectedIds: ["sib1"],
  },
  {
    name: "unknown scope kind",
    kind: "ancestor",
    selector: undefined,
    targetKind: "trigger" as EventTargetKind,
    expectedIds: [],
  },
])(
  "resolveTargets resolves $name",
  ({ kind, selector, targetKind, expectedIds }) => {
    const fixture = makeFixture();
    registerScopes();
    const event = makeEvent(fixture, targetKind);

    const result = resolveTargets(scopeTarget(kind, selector), event);

    assertEquals(
      result.map((el) => el.getAttribute("id")),
      expectedIds,
    );
  },
);
