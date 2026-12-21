/**
 * Tests for salt target resolution.
 *
 * @module
 */

import {
  assert,
  assertEquals,
  assertSame,
} from "../../runtime/tests/assert.ts";
import {
  MockDocument,
  MockElement,
  MockEvent,
} from "../../runtime/tests/dom-mock.ts";
import { queryTargets, resolveTargets } from "../src/targets.ts";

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

function setup(): MockDocument {
  const doc = new MockDocument();
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Element = MockElement;
  Reflect.deleteProperty(globalThis, "__insularScopeRegistry");
  return doc;
}

function clickEvent(target: MockElement): Event {
  const event = new MockEvent("click", { bubbles: true });
  event.currentTarget = target as unknown as EventTarget;
  return event as unknown as Event;
}

type QueryTargetsCase = {
  name: string;
  selector: string | string[];
  expectedIds: string[];
};

function makeQueryFixture(doc: MockDocument): void {
  const one = doc.createElement("div");
  one.setAttribute("id", "one");
  one.setAttribute("class", "a target");
  doc.body.appendChild(one);

  const two = doc.createElement("span");
  two.setAttribute("id", "two");
  two.setAttribute("class", "b target");
  doc.body.appendChild(two);

  const three = doc.createElement("p");
  three.setAttribute("id", "three");
  three.setAttribute("class", "a");
  three.setAttribute("data-flag", "yes");
  doc.body.appendChild(three);

  const four = doc.createElement("div");
  four.setAttribute("id", "four");
  four.setAttribute("class", "b");
  doc.body.appendChild(four);
}

const queryTargetsCases: QueryTargetsCase[] = [
  { name: "class selector", selector: ".a", expectedIds: ["one", "three"] },
  { name: "id selector", selector: "#two", expectedIds: ["two"] },
  { name: "tag selector", selector: "span", expectedIds: ["two"] },
  {
    name: "attribute selector",
    selector: "[data-flag]",
    expectedIds: ["three"],
  },
  { name: "missing selector", selector: ".missing", expectedIds: [] },
  { name: "empty selector array", selector: [], expectedIds: [] },
  {
    name: "selector array preserves selector order",
    selector: [".a", ".b"],
    expectedIds: ["one", "three", "two", "four"],
  },
  {
    name: "selector array deduplicates matches",
    selector: [".target", ".a"],
    expectedIds: ["one", "two", "three"],
  },
  {
    name: "duplicate selectors deduplicate",
    selector: ["#one", "#one"],
    expectedIds: ["one"],
  },
  {
    name: "overlapping selector ids deduplicate",
    selector: [".a", "#three"],
    expectedIds: ["one", "three"],
  },
  {
    name: "selector array skips missing entries",
    selector: ["#missing", ".b"],
    expectedIds: ["two", "four"],
  },
];

test.each(queryTargetsCases)("queryTargets: $name", (testCase) => {
  const doc = setup();
  makeQueryFixture(doc);

  const result = queryTargets(testCase.selector);

  assertEquals(
    result.map((el) => el.getAttribute("id")),
    testCase.expectedIds,
    testCase.name,
  );
});

type QueryTargetsRejectCase = {
  name: string;
  selector: unknown;
  expectedIds: string[];
  expectedErrors: number;
};

const queryTargetsRejectCases: QueryTargetsRejectCase[] = [
  { name: "number", selector: 42, expectedIds: [], expectedErrors: 1 },
  { name: "null", selector: null, expectedIds: [], expectedErrors: 1 },
  {
    name: "undefined",
    selector: undefined,
    expectedIds: [],
    expectedErrors: 1,
  },
  { name: "boolean", selector: true, expectedIds: [], expectedErrors: 1 },
  {
    name: "object",
    selector: { selector: ".a" },
    expectedIds: [],
    expectedErrors: 1,
  },
  {
    name: "array of non-strings",
    selector: [1, null, false, {}],
    expectedIds: [],
    expectedErrors: 4,
  },
  {
    name: "mixed array keeps string entries",
    selector: [42, ".a", null, ".b"],
    expectedIds: ["one", "three", "two", "four"],
    expectedErrors: 2,
  },
];

test.each(queryTargetsRejectCases)(
  "queryTargets rejects non-string selector: $name",
  (testCase) => {
    const doc = setup();
    makeQueryFixture(doc);

    const { result, errors } = captureConsoleError(() =>
      queryTargets(testCase.selector),
    );

    assertEquals(
      result.map((el) => el.getAttribute("id")),
      testCase.expectedIds,
      testCase.name,
    );
    assertEquals(errors.length, testCase.expectedErrors, testCase.name);

    for (const error of errors) {
      assert(
        error.includes("target selector"),
        `expected target selector error, got ${error}`,
      );
    }
  },
);

function installThrowingSelectors(doc: MockDocument, invalid: string[]): void {
  const original = doc.querySelectorAll.bind(doc);
  const invalidSelectors = new Set(invalid);
  doc.querySelectorAll = (selector: string) => {
    if (invalidSelectors.has(selector)) {
      throw new SyntaxError(`invalid selector: ${selector}`);
    }
    return original(selector);
  };
}

test.each([
  { name: "bang selector", selector: "!!!" },
  { name: "unclosed bracket", selector: "[" },
  { name: "unclosed attribute", selector: "a[" },
  { name: "invalid pseudo", selector: ":has(" },
])("queryTargets ignores invalid CSS selector: $name", ({ selector }) => {
  const doc = setup();
  makeQueryFixture(doc);
  installThrowingSelectors(doc, ["!!!", "[", "a[", ":has("]);

  const { result, errors } = captureConsoleError(() => queryTargets(selector));

  assertEquals(result.length, 0);
  assertEquals(errors.length, 1);
  assert(
    errors[0].includes("invalid target selector") &&
      errors[0].includes(selector),
    `expected invalid selector error for ${selector}, got ${errors[0]}`,
  );
});

test.each([
  {
    name: "invalid selector string",
    target: "!!!",
    expectedIds: [] as string[],
  },
  {
    name: "invalid selector in array",
    target: [".panel", "!!!"],
    expectedIds: ["panel"],
  },
])(
  "resolveTargets ignores invalid CSS selector: $name",
  ({ target, expectedIds }) => {
    const doc = setup();
    const { button } = makeResolveFixture(doc);
    installThrowingSelectors(doc, ["!!!", "[", "a[", ":has("]);

    const { result, errors } = captureConsoleError(() =>
      resolveTargets(target, clickEvent(button)),
    );

    assertEquals(
      result.map((el) => el.getAttribute("id")),
      expectedIds,
    );
    assertEquals(errors.length, 1);
    assert(
      errors[0].includes("invalid target selector"),
      `expected invalid selector error, got ${errors[0]}`,
    );
  },
);

type ResolveTargetEventKind = "click" | "none" | "nonElement";

type ResolveTargetsCase = {
  name: string;
  target: unknown;
  eventKind: ResolveTargetEventKind;
  expectedIds: string[];
  expectedErrors?: number;
};

function makeResolveFixture(doc: MockDocument): {
  button: MockElement;
  panel: MockElement;
} {
  doc.body.setAttribute("id", "body");
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);
  const other = doc.createElement("div");
  other.setAttribute("id", "other");
  other.setAttribute("class", "other");
  doc.body.appendChild(other);
  const button = doc.createElement("button");
  button.setAttribute("id", "trigger");
  doc.body.appendChild(button);
  return { button, panel };
}

function eventFor(
  doc: MockDocument,
  button: MockElement,
  kind: ResolveTargetEventKind,
): Event | undefined {
  if (kind === "none") {
    return undefined;
  }

  if (kind === "nonElement") {
    const event = new MockEvent("click", { bubbles: true });
    event.currentTarget = doc as unknown as EventTarget;
    return event as unknown as Event;
  }

  return clickEvent(button);
}

const resolveTargetsCases: ResolveTargetsCase[] = [
  {
    name: "omitted target resolves the event current target",
    target: undefined,
    eventKind: "click",
    expectedIds: ["trigger"],
  },
  {
    name: "self resolves the event current target",
    target: "self",
    eventKind: "click",
    expectedIds: ["trigger"],
  },
  {
    name: "document resolves document.body",
    target: "document",
    eventKind: "click",
    expectedIds: ["body"],
  },
  {
    name: "selector resolves matching elements",
    target: ".panel",
    eventKind: "click",
    expectedIds: ["panel"],
  },
  {
    name: "selector array resolves and deduplicates",
    target: [".panel", "#other", ".panel"],
    eventKind: "click",
    expectedIds: ["panel", "other"],
  },
  {
    name: "omitted target without event is empty",
    target: undefined,
    eventKind: "none",
    expectedIds: [],
  },
  {
    name: "self without event is empty",
    target: "self",
    eventKind: "none",
    expectedIds: [],
  },
  {
    name: "self with non-element current target is empty",
    target: "self",
    eventKind: "nonElement",
    expectedIds: [],
  },
  {
    name: "omitted target with non-element current target is empty",
    target: undefined,
    eventKind: "nonElement",
    expectedIds: [],
  },
  {
    name: "missing selector resolves nothing",
    target: ".missing",
    eventKind: "click",
    expectedIds: [],
  },
  {
    name: "empty selector array resolves nothing",
    target: [],
    eventKind: "click",
    expectedIds: [],
  },
  {
    name: "unknown selector resolves nothing",
    target: "nope",
    eventKind: "click",
    expectedIds: [],
  },
  {
    name: "number target resolves nothing",
    target: 42,
    eventKind: "click",
    expectedIds: [],
    expectedErrors: 1,
  },
  {
    name: "null target resolves nothing",
    target: null,
    eventKind: "click",
    expectedIds: [],
    expectedErrors: 1,
  },
  {
    name: "boolean target resolves nothing",
    target: true,
    eventKind: "click",
    expectedIds: [],
    expectedErrors: 1,
  },
  {
    name: "plain object target resolves nothing",
    target: {},
    eventKind: "click",
    expectedIds: [],
    expectedErrors: 1,
  },
  {
    name: "scope target with null scope resolves nothing",
    target: { _salt_scope: null },
    eventKind: "click",
    expectedIds: [],
    expectedErrors: 1,
  },
  {
    name: "scope target with non-string kind resolves nothing",
    target: { _salt_scope: { kind: 1 } },
    eventKind: "click",
    expectedIds: [],
    expectedErrors: 1,
  },
  {
    name: "array of non-string targets resolves nothing",
    target: [42, null],
    eventKind: "click",
    expectedIds: [],
    expectedErrors: 2,
  },
  {
    name: "mixed target array keeps string selectors",
    target: [".panel", 42, null],
    eventKind: "click",
    expectedIds: ["panel"],
    expectedErrors: 2,
  },
];

test.each(resolveTargetsCases)("resolveTargets: $name", (testCase) => {
  const doc = setup();
  const { button } = makeResolveFixture(doc);
  const event = eventFor(doc, button, testCase.eventKind);

  const { result: targets, errors } = captureConsoleError(() =>
    resolveTargets(testCase.target, event),
  );

  assertEquals(
    targets.map((el) => el.getAttribute("id")),
    testCase.expectedIds,
    testCase.name,
  );
  assertEquals(errors.length, testCase.expectedErrors ?? 0, testCase.name);
});

function scopeTarget(kind: string, selector?: string): unknown {
  return { _salt_scope: { kind, selector } };
}

test.each([
  {
    name: "missing registry",
    install: (_doc: MockDocument) => {},
    target: scopeTarget("parent"),
    withEvent: true,
    expectedIds: [],
  },
  {
    name: "registry is not an object",
    install: (doc: MockDocument) => {
      void doc;
      (
        globalThis as unknown as Record<string, unknown>
      ).__insularScopeRegistry = 42;
    },
    target: scopeTarget("parent"),
    withEvent: true,
    expectedIds: [],
  },
  {
    name: "registry is an array",
    install: (doc: MockDocument) => {
      void doc;
      (
        globalThis as unknown as Record<string, unknown>
      ).__insularScopeRegistry = [];
    },
    target: scopeTarget("parent"),
    withEvent: true,
    expectedIds: [],
  },
  {
    name: "missing event",
    install: (doc: MockDocument) => {
      void doc;
      (
        globalThis as unknown as Record<string, unknown>
      ).__insularScopeRegistry = {
        parent: () => [],
      };
    },
    target: scopeTarget("parent"),
    withEvent: false,
    expectedIds: [],
  },
  {
    name: "missing resolver",
    install: (doc: MockDocument) => {
      void doc;
      (
        globalThis as unknown as Record<string, unknown>
      ).__insularScopeRegistry = {};
    },
    target: scopeTarget("parent"),
    withEvent: true,
    expectedIds: [],
  },
  {
    name: "resolver is not a function",
    install: (doc: MockDocument) => {
      void doc;
      (
        globalThis as unknown as Record<string, unknown>
      ).__insularScopeRegistry = { parent: "nope" };
    },
    target: scopeTarget("parent"),
    withEvent: true,
    expectedIds: [],
  },
])(
  "resolveTargets scope registry: $name",
  ({ install, target, withEvent, expectedIds }) => {
    const doc = setup();
    const { button } = makeResolveFixture(doc);
    install(doc);
    const event = withEvent ? clickEvent(button) : undefined;

    const targets = resolveTargets(target, event);

    assertEquals(
      targets.map((el) => el.getAttribute("id")),
      expectedIds,
    );
  },
);

test("resolveTargets passes kind selector and event to the scope resolver", () => {
  const doc = setup();
  const { button, panel } = makeResolveFixture(doc);
  const calls: Array<{
    selector: unknown;
    event: Event;
    currentTarget: EventTarget | null;
  }> = [];

  (globalThis as unknown as Record<string, unknown>).__insularScopeRegistry = {
    custom: (selector: unknown, event: Event) => {
      calls.push({ selector, event, currentTarget: event.currentTarget });
      return [panel];
    },
  };

  const event = clickEvent(button);
  const targets = resolveTargets(scopeTarget("custom", ".panel"), event);

  assertEquals(targets.length, 1);
  assertEquals(targets[0].getAttribute("id"), "panel");
  assertEquals(calls.length, 1);
  assertEquals(calls[0].selector, ".panel");
  assertSame(calls[0].event, event);
  assertSame(calls[0].currentTarget, button as unknown as EventTarget);
});
