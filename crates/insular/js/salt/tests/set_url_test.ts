/**
 * Tests for the salt URL action.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import {
  MockDocument,
  MockElement,
  MockEvent,
} from "../../runtime/tests/dom-mock.ts";
import { setUrl } from "../src/actions/set-url.ts";
import { resolveClosest } from "../src/scopes/closest.ts";

type HistoryCall = { kind: "replace" | "push"; state: unknown; url: string };

function installHistory(state: unknown = null): {
  calls: HistoryCall[];
  restore: () => void;
} {
  const calls: HistoryCall[] = [];
  const fake = {
    state,
    replaceState(nextState: unknown, _title: string, url: string) {
      calls.push({ kind: "replace", state: nextState, url });
    },
    pushState(nextState: unknown, _title: string, url: string) {
      calls.push({ kind: "push", state: nextState, url });
    },
  };
  const globals = globalThis as unknown as Record<string, unknown>;
  const had = Object.prototype.hasOwnProperty.call(globals, "history");
  const previous = globals.history;
  globals.history = fake;

  return {
    calls,
    restore() {
      if (had) globals.history = previous;
      else Reflect.deleteProperty(globals, "history");
    },
  };
}

function setup(): MockDocument {
  const doc = new MockDocument();
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Element = MockElement;
  (globalThis as unknown as Record<string, unknown>).__insularScopeRegistry = {
    closest: resolveClosest,
  };
  return doc;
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

test("setUrl replaces the URL from a static literal", () => {
  const doc = setup();
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);
  const history = installHistory({ from: "state" });

  try {
    setUrl(clickEvent(trigger), ["?tab=details", "replace"]);
    assertEquals(history.calls, [
      { kind: "replace", state: { from: "state" }, url: "?tab=details" },
    ]);
  } finally {
    history.restore();
  }
});

test("setUrl pushes the URL from a static literal", () => {
  const doc = setup();
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);
  const history = installHistory();

  try {
    setUrl(clickEvent(trigger), ["/products/desk", "push"]);
    assertEquals(history.calls, [
      { kind: "push", state: null, url: "/products/desk" },
    ]);
  } finally {
    history.restore();
  }
});

test("setUrl reads the URL from the trigger's href", () => {
  const doc = setup();
  const trigger = doc.createElement("a");
  trigger.setAttribute("href", "?product=desk");
  doc.body.appendChild(trigger);
  const history = installHistory();

  try {
    setUrl(clickEvent(trigger), ["self", "href", "replace"]);
    assertEquals(history.calls, [
      { kind: "replace", state: null, url: "?product=desk" },
    ]);
  } finally {
    history.restore();
  }
});

test("setUrl reads the URL from a data attribute on a selector target", () => {
  const doc = setup();
  const card = doc.createElement("div");
  card.setAttribute("id", "card");
  card.setAttribute("data-url", "?product=chair");
  doc.body.appendChild(card);
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);
  const history = installHistory();

  try {
    setUrl(clickEvent(trigger), ["#card", "data-url", "push"]);
    assertEquals(history.calls, [
      { kind: "push", state: null, url: "?product=chair" },
    ]);
  } finally {
    history.restore();
  }
});

test("setUrl reads the URL from a scope target", () => {
  const doc = setup();
  const item = doc.createElement("div");
  item.setAttribute("class", "item");
  item.setAttribute("data-url", "?item=2");
  doc.body.appendChild(item);
  const trigger = doc.createElement("button");
  item.appendChild(trigger);
  const history = installHistory();

  try {
    setUrl(clickEvent(trigger), [
      { _salt_scope: { kind: "closest", selector: ".item" } },
      "data-url",
      "replace",
    ]);
    assertEquals(history.calls, [
      { kind: "replace", state: null, url: "?item=2" },
    ]);
  } finally {
    history.restore();
  }
});

test("setUrl skips targets without the attribute and uses the first match", () => {
  const doc = setup();
  const first = doc.createElement("div");
  first.setAttribute("id", "a");
  doc.body.appendChild(first);
  const second = doc.createElement("div");
  second.setAttribute("id", "b");
  second.setAttribute("data-url", "?item=b");
  doc.body.appendChild(second);
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);
  const history = installHistory();

  try {
    setUrl(clickEvent(trigger), [["#a", "#b"], "data-url", "replace"]);
    assertEquals(history.calls, [
      { kind: "replace", state: null, url: "?item=b" },
    ]);
  } finally {
    history.restore();
  }
});

type NoOpCase = {
  name: string;
  args: unknown[];
  attr?: string;
  attrValue?: string;
};

const noOpCases: NoOpCase[] = [
  {
    name: "attribute target missing",
    args: ["#missing", "href", "replace"],
  },
  {
    name: "attribute missing on the target",
    args: ["self", "href", "push"],
  },
  {
    name: "attribute value is empty",
    args: ["self", "href", "replace"],
    attr: "href",
    attrValue: "",
  },
  {
    name: "scope target matches nothing",
    args: [
      { _salt_scope: { kind: "closest", selector: ".item" } },
      "data-url",
      "push",
    ],
    attr: "data-url",
    attrValue: "?never=used",
  },
  {
    name: "empty static literal",
    args: ["", "replace"],
  },
];

test.each(noOpCases)("setUrl does nothing when $name", (testCase) => {
  const doc = setup();
  const trigger = doc.createElement("button");
  if (testCase.attr && testCase.attrValue !== undefined)
    trigger.setAttribute(testCase.attr, testCase.attrValue);
  doc.body.appendChild(trigger);
  const history = installHistory();

  try {
    setUrl(clickEvent(trigger), testCase.args);
    assertEquals(history.calls, [], testCase.name);
  } finally {
    history.restore();
  }
});

test("setUrl is a no-op when history is missing", () => {
  const doc = setup();
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);
  const globals = globalThis as unknown as Record<string, unknown>;
  const previous = globals.history;
  const had = Object.prototype.hasOwnProperty.call(globals, "history");
  Reflect.deleteProperty(globals, "history");

  try {
    setUrl(clickEvent(trigger), ["?tab=details", "push"]);
  } finally {
    if (had) globals.history = previous;
  }
});

test("setUrl invalid mode logs an error and is a no-op", () => {
  const doc = setup();
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);
  const history = installHistory();

  try {
    const { errors } = captureConsoleError(() => {
      setUrl(clickEvent(trigger), ["?tab=details", "navigate"]);
    });
    assertEquals(history.calls, []);
    assertEquals(errors.length, 1);
    assertEquals(errors[0].includes("set-url"), true);
  } finally {
    history.restore();
  }
});

test("setUrl non-string attribute name logs an error and is a no-op", () => {
  const doc = setup();
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);
  const history = installHistory();

  try {
    const { errors } = captureConsoleError(() => {
      setUrl(clickEvent(trigger), ["self", 42, "replace"]);
    });
    assertEquals(history.calls, []);
    assertEquals(errors.length, 1);
    assertEquals(errors[0].includes("set-url"), true);
  } finally {
    history.restore();
  }
});

test("setUrl empty attribute name logs an error and is a no-op", () => {
  const doc = setup();
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);
  const history = installHistory();

  try {
    const { errors } = captureConsoleError(() => {
      setUrl(clickEvent(trigger), ["self", "", "push"]);
    });
    assertEquals(history.calls, []);
    assertEquals(errors.length, 1);
    assertEquals(errors[0].includes("set-url"), true);
  } finally {
    history.restore();
  }
});

test("setUrl non-string literal URL logs an error and is a no-op", () => {
  const doc = setup();
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);
  const history = installHistory();

  try {
    const { errors } = captureConsoleError(() => {
      setUrl(clickEvent(trigger), [42, "replace"]);
    });
    assertEquals(history.calls, []);
    assertEquals(errors.length, 1);
    assertEquals(errors[0].includes("set-url"), true);
  } finally {
    history.restore();
  }
});
