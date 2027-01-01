/**
 * Tests for salt action argument validation.
 *
 * @module
 */

import { assert, assertEquals } from "../../runtime/tests/assert.ts";
import {
  MockCustomEvent,
  MockDocument,
  MockElement,
  MockEvent,
} from "../../runtime/tests/dom-mock.ts";
import { addClass } from "../src/actions/add-class.ts";
import { getComponent } from "../src/actions/get-component.ts";
import { get } from "../src/actions/get.ts";
import { hide } from "../src/actions/hide.ts";
import { postComponent } from "../src/actions/post-component.ts";
import { post } from "../src/actions/post.ts";
import { putComponent } from "../src/actions/put-component.ts";
import { removeClass } from "../src/actions/remove-class.ts";
import { send } from "../src/actions/send.ts";
import { show } from "../src/actions/show.ts";
import { toggle } from "../src/actions/toggle.ts";

function setup(): MockDocument {
  const doc = new MockDocument();
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Element = MockElement;
  (globalThis as unknown as Record<string, unknown>).Event = MockEvent;
  (globalThis as unknown as Record<string, unknown>).CustomEvent =
    MockCustomEvent;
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

type InvalidArgCase = {
  name: string;
  action: (event: Event, args: unknown[]) => void;
  actionName: string;
  args: unknown[];
  fragments: string[];
};

const classArgCases = (
  action: (event: Event, args: unknown[]) => void,
  actionName: string,
): InvalidArgCase[] => [
  {
    name: `${actionName}: missing className`,
    action,
    actionName,
    args: ["#panel"],
    fragments: ["missing className"],
  },
  {
    name: `${actionName}: non-string className`,
    action,
    actionName,
    args: ["#panel", 42],
    fragments: ["bad className"],
  },
  {
    name: `${actionName}: empty className`,
    action,
    actionName,
    args: ["#panel", ""],
    fragments: ["bad className"],
  },
  {
    name: `${actionName}: non-string target`,
    action,
    actionName,
    args: [42, "on"],
    fragments: ["bad target", "target selector must be a string"],
  },
  {
    name: `${actionName}: mixed target array`,
    action,
    actionName,
    args: [["#panel", 42], "on"],
    fragments: ["bad target", "target selector must be a string"],
  },
];

const bridgeArgCases = (
  action: (event: Event, args: unknown[]) => void,
  actionName: string,
): InvalidArgCase[] => [
  {
    name: `${actionName}: missing url`,
    action,
    actionName,
    args: [],
    fragments: ["missing url"],
  },
  {
    name: `${actionName}: non-string url`,
    action,
    actionName,
    args: [42],
    fragments: ["bad url"],
  },
  {
    name: `${actionName}: empty url`,
    action,
    actionName,
    args: [""],
    fragments: ["bad url"],
  },
  {
    name: `${actionName}: non-string target`,
    action,
    actionName,
    args: ["/partial", 42],
    fragments: ["bad target", "target selector must be a string"],
  },
  {
    name: `${actionName}: non-string swap`,
    action,
    actionName,
    args: ["/partial", "#panel", 42],
    fragments: ["bad swap"],
  },
];

const invalidArgCases: InvalidArgCase[] = [
  ...classArgCases(addClass, "add-class"),
  ...classArgCases(removeClass, "remove-class"),
  ...classArgCases(toggle, "toggle"),
  {
    name: "show: non-string target",
    action: show,
    actionName: "show",
    args: [42],
    fragments: ["bad target", "target selector must be a string"],
  },
  {
    name: "show: mixed target array",
    action: show,
    actionName: "show",
    args: [["#panel", 42]],
    fragments: ["bad target", "target selector must be a string"],
  },
  {
    name: "hide: non-string target",
    action: hide,
    actionName: "hide",
    args: [42],
    fragments: ["bad target", "target selector must be a string"],
  },
  {
    name: "hide: mixed target array",
    action: hide,
    actionName: "hide",
    args: [["#panel", 42]],
    fragments: ["bad target", "target selector must be a string"],
  },
  {
    name: "send: missing target and kind",
    action: send,
    actionName: "send",
    args: [],
    fragments: ["missing target", "missing kind"],
  },
  {
    name: "send: missing kind",
    action: send,
    actionName: "send",
    args: ["#panel"],
    fragments: ["missing kind"],
  },
  {
    name: "send: non-string kind",
    action: send,
    actionName: "send",
    args: ["#panel", 42],
    fragments: ["bad kind"],
  },
  {
    name: "send: empty kind",
    action: send,
    actionName: "send",
    args: ["#panel", ""],
    fragments: ["bad kind"],
  },
  {
    name: "send: non-string target",
    action: send,
    actionName: "send",
    args: [42, "save"],
    fragments: ["bad target", "target selector must be a string"],
  },
  ...bridgeArgCases(get, "get"),
  ...bridgeArgCases(getComponent, "get-component"),
  ...bridgeArgCases(post, "post"),
  ...bridgeArgCases(postComponent, "post-component"),
  ...bridgeArgCases(putComponent, "put-component"),
];

test.each(invalidArgCases)(
  "action rejects invalid arguments: $name",
  (testCase) => {
    const doc = setup();
    const trigger = doc.createElement("button");
    doc.body.appendChild(trigger);
    const panel = doc.createElement("div");
    panel.setAttribute("id", "panel");
    panel.setAttribute("class", "keep");
    panel.setAttribute("hidden", "");
    doc.body.appendChild(panel);

    let fetchCalls = 0;
    (globalThis as unknown as Record<string, unknown>).fetch = () => {
      fetchCalls += 1;
      return Promise.resolve({
        ok: true,
        text: () => Promise.resolve(""),
      });
    };

    let messages = 0;
    panel.addEventListener("insular:message", () => {
      messages += 1;
    });

    const { errors } = captureConsoleError(() => {
      testCase.action(clickEvent(trigger), testCase.args);
    });

    assertEquals(errors.length, 1, testCase.name);
    assert(
      errors[0].includes(`insular: ${testCase.actionName}:`),
      `expected action name in ${errors[0]}`,
    );

    for (const fragment of testCase.fragments) {
      assert(
        errors[0].includes(fragment),
        `expected ${fragment} in ${errors[0]}`,
      );
    }

    assertEquals(fetchCalls, 0, testCase.name);
    assertEquals(messages, 0, testCase.name);
    assertEquals(panel.className, "keep", testCase.name);
    assertEquals(panel.hasAttribute("hidden"), true, testCase.name);
  },
);

test("invalid action arguments are reported together in order", () => {
  const doc = setup();
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);

  const { errors } = captureConsoleError(() => {
    addClass(clickEvent(trigger), []);
  });

  assertEquals(errors.length, 1);
  assert(errors[0].includes("missing target"), errors[0]);
  assert(errors[0].includes("missing className"), errors[0]);
  assert(
    errors[0].indexOf("missing target") <
      errors[0].indexOf("missing className"),
  );
});

test.each([
  { name: "undefined target", action: show, args: [] },
  { name: "hide undefined target", action: hide, args: [] },
])("$name stays valid for visibility actions", ({ action, args }) => {
  const doc = setup();
  const trigger = doc.createElement("button");
  doc.body.appendChild(trigger);
  trigger.setAttribute("hidden", "");

  const { errors } = captureConsoleError(() => {
    action(clickEvent(trigger), args);
  });

  assertEquals(errors.length, 0);
});
