/**
 * Tests for the salt client runtime.
 *
 * @module
 */

import { assert, assertEquals } from "../../runtime/tests/assert.ts";
import {
  MockCustomEvent,
  MockDocument,
  MockEvent,
} from "../../runtime/tests/dom-mock.ts";
import {
  fail,
  isObject,
  mount,
  parseFields,
  parseObject,
  type Registry,
  type Scope,
} from "../src/core.ts";
import { mountAll, registry } from "../src/mod.ts";

function setup(): MockDocument {
  const doc = new MockDocument();
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Event = MockEvent;
  (globalThis as unknown as Record<string, unknown>).CustomEvent =
    MockCustomEvent;
  return doc;
}

function saltAttr(event: string, binding: unknown): [string, string] {
  return [`data-insular-salt-${event}`, JSON.stringify(binding)];
}

function keyEvent(
  type: string,
  key: string,
  init: Record<string, unknown> = {},
): Event {
  const event = new MockEvent(type);
  Object.assign(event, { key }, init);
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

function recordingRegistry(matchesResult = true): {
  registry: Registry;
  actions: Array<{ name: string; args: unknown[] }>;
  modifiers: string[];
  filters: string[][];
  order: string[];
} {
  const actions: Array<{ name: string; args: unknown[] }> = [];
  const modifiers: string[] = [];
  const filters: string[][] = [];
  const order: string[] = [];

  return {
    actions,
    modifiers,
    filters,
    order,
    registry: {
      actions: {
        record: (_event, args) => {
          actions.push({ name: "record", args });
          order.push("action");
        },
      },
      modifiers: {
        mark: () => {
          modifiers.push("mark");
          order.push("modifier");
        },
      },
      matches: (_event, filterList) => {
        filters.push(filterList);
        return matchesResult;
      },
    },
  };
}

test.each([
  { name: "empty message", error: "" },
  { name: "single message", error: "not an object" },
  { name: "joined messages", error: "invalid m; invalid f" },
])("fail wraps $name", ({ error }) => {
  assertEquals(fail(error), { ok: false, error });
});

test.each([
  { name: "plain object", value: {}, expected: true },
  { name: "object with keys", value: { a: 1 }, expected: true },
  {
    name: "null-prototype object",
    value: Object.create(null) as unknown,
    expected: true,
  },
  { name: "null", value: null, expected: false },
  { name: "undefined", value: undefined, expected: false },
  { name: "array", value: [], expected: false },
  { name: "string", value: "x", expected: false },
  { name: "number", value: 1, expected: false },
  { name: "boolean", value: true, expected: false },
  { name: "function", value: () => {}, expected: false },
])("isObject handles $name", ({ value, expected }) => {
  assertEquals(isObject(value), expected);
});

type ParseObjectCase = {
  name: string;
  raw: string;
  ok: boolean;
  value?: Record<string, unknown>;
  errorIncludes?: string;
};

const parseObjectCases: ParseObjectCase[] = [
  { name: "empty object", raw: "{}", ok: true, value: {} },
  {
    name: "nested object",
    raw: '{"a":{"b":[1,2]},"c":"x"}',
    ok: true,
    value: { a: { b: [1, 2] }, c: "x" },
  },
  {
    name: "whitespace around object",
    raw: ' \n {"a":1}\t',
    ok: true,
    value: { a: 1 },
  },
  {
    name: "hostile prototype-named key stays data",
    raw: '{"__proto__":{"polluted":true}}',
    ok: true,
    value: JSON.parse('{"__proto__":{"polluted":true}}'),
  },
  {
    name: "malformed JSON",
    raw: "{",
    ok: false,
  },
  { name: "empty string", raw: "", ok: false },
  { name: "whitespace only", raw: "   ", ok: false },
  {
    name: "JSON null",
    raw: "null",
    ok: false,
    errorIncludes: "not an object",
  },
  {
    name: "JSON array",
    raw: "[]",
    ok: false,
    errorIncludes: "not an object",
  },
  {
    name: "JSON number",
    raw: "123",
    ok: false,
    errorIncludes: "not an object",
  },
  {
    name: "JSON string",
    raw: '"text"',
    ok: false,
    errorIncludes: "not an object",
  },
  {
    name: "JSON boolean",
    raw: "true",
    ok: false,
    errorIncludes: "not an object",
  },
  { name: "JSON undefined literal", raw: "undefined", ok: false },
  { name: "truncated object", raw: '{"a":}', ok: false },
];

test.each(parseObjectCases)("parseObject handles $name", (testCase) => {
  const result = parseObject(testCase.raw);

  assertEquals(result.ok, testCase.ok, testCase.name);

  if (result.ok) {
    assertEquals(result.value, testCase.value, testCase.name);
    return;
  }

  assert(result.error.length > 0, testCase.name);

  if (testCase.errorIncludes !== undefined) {
    assert(
      result.error.includes(testCase.errorIncludes),
      `${testCase.name}: expected ${testCase.errorIncludes} in ${result.error}`,
    );
  }
});

type ParseFieldsCase = {
  name: string;
  raw: string;
  spec: Record<string, boolean>;
  ok: boolean;
  fields?: Record<string, string>;
  object?: Record<string, unknown>;
  errorEquals?: string;
  errorIncludes?: string;
};

const parseFieldsCases: ParseFieldsCase[] = [
  {
    name: "required and optional present",
    raw: '{"name":"Ada","note":"hi"}',
    spec: { name: true, note: false },
    ok: true,
    fields: { name: "Ada", note: "hi" },
    object: { name: "Ada", note: "hi" },
  },
  {
    name: "optional field missing",
    raw: '{"name":"Ada"}',
    spec: { name: true, note: false },
    ok: true,
    fields: { name: "Ada" },
    object: { name: "Ada" },
  },
  {
    name: "optional empty string is a string",
    raw: '{"name":"Ada","note":""}',
    spec: { name: true, note: false },
    ok: true,
    fields: { name: "Ada", note: "" },
    object: { name: "Ada", note: "" },
  },
  {
    name: "extra fields are preserved on object",
    raw: '{"name":"Ada","extra":42}',
    spec: { name: true },
    ok: true,
    fields: { name: "Ada" },
    object: { name: "Ada", extra: 42 },
  },
  {
    name: "empty spec accepts any object",
    raw: '{"x":1}',
    spec: {},
    ok: true,
    fields: {},
    object: { x: 1 },
  },
  {
    name: "required field missing",
    raw: "{}",
    spec: { name: true },
    ok: false,
    errorEquals: "invalid name",
  },
  {
    name: "required field null",
    raw: '{"name":null}',
    spec: { name: true },
    ok: false,
    errorEquals: "invalid name",
  },
  {
    name: "required field number",
    raw: '{"name":5}',
    spec: { name: true },
    ok: false,
    errorEquals: "invalid name",
  },
  {
    name: "required field boolean",
    raw: '{"name":false}',
    spec: { name: true },
    ok: false,
    errorEquals: "invalid name",
  },
  {
    name: "required field array",
    raw: '{"name":[]}',
    spec: { name: true },
    ok: false,
    errorEquals: "invalid name",
  },
  {
    name: "required field object",
    raw: '{"name":{}}',
    spec: { name: true },
    ok: false,
    errorEquals: "invalid name",
  },
  {
    name: "optional field wrong type number",
    raw: '{"note":5}',
    spec: { note: false },
    ok: false,
    errorEquals: "invalid note",
  },
  {
    name: "optional field wrong type null",
    raw: '{"note":null}',
    spec: { note: false },
    ok: false,
    errorEquals: "invalid note",
  },
  {
    name: "optional field wrong type array",
    raw: '{"note":[]}',
    spec: { note: false },
    ok: false,
    errorEquals: "invalid note",
  },
  {
    name: "reports every invalid field in spec order",
    raw: '{"a":1,"b":2,"c":"ok"}',
    spec: { a: true, b: false, c: true },
    ok: false,
    errorEquals: "invalid a; invalid b",
  },
  {
    name: "malformed JSON",
    raw: "{",
    spec: { name: true },
    ok: false,
  },
  {
    name: "empty string",
    raw: "",
    spec: { name: true },
    ok: false,
  },
  {
    name: "array JSON",
    raw: "[]",
    spec: { name: true },
    ok: false,
    errorEquals: "not an object",
  },
  {
    name: "null JSON",
    raw: "null",
    spec: { name: true },
    ok: false,
    errorEquals: "not an object",
  },
];

test.each(parseFieldsCases)("parseFields handles $name", (testCase) => {
  const result = parseFields(testCase.raw, testCase.spec);

  assertEquals(result.ok, testCase.ok, testCase.name);

  if (result.ok) {
    assertEquals(result.value.fields, testCase.fields, testCase.name);
    assertEquals(result.value.object, testCase.object, testCase.name);
    return;
  }

  assert(result.error.length > 0, testCase.name);

  if (testCase.errorEquals !== undefined) {
    assertEquals(result.error, testCase.errorEquals, testCase.name);
  }

  if (testCase.errorIncludes !== undefined) {
    assert(
      result.error.includes(testCase.errorIncludes),
      `${testCase.name}: expected ${testCase.errorIncludes} in ${result.error}`,
    );
  }
});

type MountActionCase = {
  name: string;
  binding: { m: string[]; f: string[]; a: unknown[] };
  expectedActions: Array<{ name: string; args: unknown[] }>;
  expectedOrder: string[];
};

const mountActionCases: MountActionCase[] = [
  {
    name: "action with arguments",
    binding: { m: [], f: [], a: ["record", "x", 2] },
    expectedActions: [{ name: "record", args: ["x", 2] }],
    expectedOrder: ["action"],
  },
  {
    name: "action without arguments",
    binding: { m: [], f: [], a: ["record"] },
    expectedActions: [{ name: "record", args: [] }],
    expectedOrder: ["action"],
  },
  {
    name: "empty action array is ignored",
    binding: { m: [], f: [], a: [] },
    expectedActions: [],
    expectedOrder: [],
  },
  {
    name: "empty action name is ignored",
    binding: { m: [], f: [], a: ["", "x"] },
    expectedActions: [],
    expectedOrder: [],
  },
  {
    name: "non-string action name is ignored",
    binding: { m: [], f: [], a: [42, "x"] },
    expectedActions: [],
    expectedOrder: [],
  },
  {
    name: "unknown action is ignored",
    binding: { m: [], f: [], a: ["missing"] },
    expectedActions: [],
    expectedOrder: [],
  },
  {
    name: "unknown modifier is ignored",
    binding: { m: ["missing"], f: [], a: ["record"] },
    expectedActions: [{ name: "record", args: [] }],
    expectedOrder: ["action"],
  },
  {
    name: "modifiers run before the action in order",
    binding: { m: ["mark", "missing", "mark"], f: [], a: ["record"] },
    expectedActions: [{ name: "record", args: [] }],
    expectedOrder: ["modifier", "modifier", "action"],
  },
];

test.each(mountActionCases)(
  "mount handles binding: $name",
  ({ binding, expectedActions, expectedOrder }) => {
    const doc = setup();
    const { registry: custom, actions, order } = recordingRegistry();

    const button = doc.createElement("button");
    button.setAttribute(...saltAttr("click", binding));
    doc.body.appendChild(button);

    mount(doc.body as unknown as Scope, custom);
    button.dispatchEvent(new Event("click", { bubbles: true }));

    assertEquals(actions, expectedActions);
    assertEquals(order, expectedOrder);
  },
);

type InvalidBindingCase = {
  name: string;
  value: string;
  errorIncludes: string[];
};

const invalidBindingCases: InvalidBindingCase[] = [
  {
    name: "malformed JSON",
    value: "{",
    errorIncludes: ["data-insular-salt-click"],
  },
  {
    name: "empty value",
    value: "",
    errorIncludes: ["data-insular-salt-click"],
  },
  {
    name: "array JSON",
    value: "[]",
    errorIncludes: ["data-insular-salt-click", "not an object"],
  },
  {
    name: "null JSON",
    value: "null",
    errorIncludes: ["data-insular-salt-click", "not an object"],
  },
  {
    name: "missing fields",
    value: "{}",
    errorIncludes: ["invalid m", "invalid f", "invalid a"],
  },
  {
    name: "wrong field types",
    value: JSON.stringify({ m: "x", f: [1], a: "nope" }),
    errorIncludes: ["invalid m", "invalid f", "invalid a"],
  },
  {
    name: "missing action array",
    value: JSON.stringify({ m: [], f: [] }),
    errorIncludes: ["invalid a"],
  },
  {
    name: "action object instead of array",
    value: JSON.stringify({ m: [], f: [], a: {} }),
    errorIncludes: ["invalid a"],
  },
];

test.each(invalidBindingCases)(
  "mount reports invalid binding: $name",
  ({ value, errorIncludes }) => {
    const doc = setup();
    const { registry: custom, actions } = recordingRegistry();

    const button = doc.createElement("button");
    button.setAttribute("data-insular-salt-click", value);
    doc.body.appendChild(button);

    const { errors } = captureConsoleError(() => {
      mount(doc.body as unknown as Scope, custom);
      button.dispatchEvent(new Event("click", { bubbles: true }));
    });

    assertEquals(actions.length, 0);
    assertEquals(errors.length, 1, value);

    for (const fragment of errorIncludes) {
      assert(
        errors[0].includes(fragment),
        `expected ${fragment} in ${errors[0]}`,
      );
    }
  },
);

test("mount keeps a valid binding beside an invalid one", () => {
  const doc = setup();
  const { registry: custom, actions } = recordingRegistry();
  const button = doc.createElement("button");
  button.setAttribute("data-insular-salt-click", "{");
  button.setAttribute(
    ...saltAttr("keydown", { m: [], f: [], a: ["record", "ok"] }),
  );
  doc.body.appendChild(button);

  const { errors } = captureConsoleError(() => {
    mount(doc.body as unknown as Scope, custom);
    button.dispatchEvent(keyEvent("keydown", "Enter"));
  });

  assertEquals(errors.length, 1);
  assertEquals(actions, [{ name: "record", args: ["ok"] }]);
});

test.each([
  {
    name: "inherited action name",
    binding: { m: [], f: [], a: ["toString"] },
    expectedCalls: [],
  },
  {
    name: "inherited modifier name",
    binding: { m: ["toString"], f: [], a: ["record", "ok"] },
    expectedCalls: ["action:ok"],
  },
  {
    name: "inherited modifier and action names",
    binding: { m: ["valueOf"], f: [], a: ["constructor"] },
    expectedCalls: [],
  },
])(
  "mount ignores prototype-inherited names: $name",
  ({ binding, expectedCalls }) => {
    const doc = setup();
    const calls: string[] = [];
    const inherited = () => {
      calls.push("inherited");
      return "";
    };
    const proto = {
      toString: inherited,
      valueOf: inherited,
      constructor: inherited,
    };
    const actions = Object.assign(Object.create(proto), {
      record: (_event: Event, args: unknown[]) => {
        calls.push(`action:${String(args[0])}`);
      },
    }) as Registry["actions"];
    const modifiers = Object.assign(Object.create(proto), {
      mark: () => {
        calls.push("modifier");
      },
    }) as Registry["modifiers"];
    const custom: Registry = {
      actions,
      modifiers,
      matches: () => true,
    };

    const button = doc.createElement("button");
    button.setAttribute(...saltAttr("click", binding));
    doc.body.appendChild(button);

    mount(doc.body as unknown as Scope, custom);
    button.dispatchEvent(new Event("click", { bubbles: true }));

    assertEquals(calls, expectedCalls);
  },
);

test("mount ignores extra binding fields", () => {
  const doc = setup();
  const { registry: custom, actions } = recordingRegistry();
  const button = doc.createElement("button");
  button.setAttribute(
    ...saltAttr("click", {
      m: [],
      f: [],
      a: ["record"],
      extra: { ignored: true },
    }),
  );
  doc.body.appendChild(button);

  mount(doc.body as unknown as Scope, custom);
  button.dispatchEvent(new Event("click", { bubbles: true }));

  assertEquals(actions, [{ name: "record", args: [] }]);
});

test.each([
  {
    name: "filters empty",
    filters: [],
    matchesResult: false,
    expectedFilterCalls: 0,
    expectedActions: [{ name: "record", args: [] }],
  },
  {
    name: "filters reject",
    filters: ["ctrl"],
    matchesResult: false,
    expectedFilterCalls: 1,
    expectedActions: [],
  },
  {
    name: "filters accept",
    filters: ["ctrl"],
    matchesResult: true,
    expectedFilterCalls: 1,
    expectedActions: [{ name: "record", args: [] }],
  },
])(
  "mount applies filters: $name",
  ({ filters, matchesResult, expectedFilterCalls, expectedActions }) => {
    const doc = setup();
    const {
      registry: custom,
      actions,
      filters: seen,
    } = recordingRegistry(matchesResult);
    const button = doc.createElement("button");
    button.setAttribute(
      ...saltAttr("click", { m: [], f: filters, a: ["record"] }),
    );
    doc.body.appendChild(button);

    mount(doc.body as unknown as Scope, custom);
    button.dispatchEvent(new Event("click", { bubbles: true }));

    assertEquals(seen.length, expectedFilterCalls);
    assertEquals(actions, expectedActions);
  },
);

test.each([
  {
    name: "esc",
    eventType: "keydown",
    key: "Escape",
    init: {},
    filters: ["esc"],
    actionFires: true,
    defaultPrevented: true,
  },
  {
    name: "ctrl+s with prevent-default",
    eventType: "keydown",
    key: "s",
    init: { ctrlKey: true },
    filters: ["ctrl", "s"],
    actionFires: true,
    defaultPrevented: true,
  },
  {
    name: "wrong key",
    eventType: "keydown",
    key: "Enter",
    init: {},
    filters: ["esc"],
    actionFires: false,
    defaultPrevented: false,
  },
  {
    name: "missing ctrl modifier",
    eventType: "keydown",
    key: "s",
    init: {},
    filters: ["ctrl", "s"],
    actionFires: false,
    defaultPrevented: false,
  },
  {
    name: "non-keyboard event never matches",
    eventType: "click",
    key: "Escape",
    init: {},
    filters: ["esc"],
    actionFires: false,
    defaultPrevented: false,
  },
])(
  "mount applies keyboard filter: $name",
  ({ eventType, key, init, filters, actionFires, defaultPrevented }) => {
    const doc = setup();
    const input = doc.createElement("input");
    input.setAttribute(
      ...saltAttr(eventType, {
        m: ["prevent-default"],
        f: filters,
        a: ["send", ".target", "close"],
      }),
    );
    doc.body.appendChild(input);

    const target = doc.createElement("div");
    target.setAttribute("class", "target");
    doc.body.appendChild(target);

    mount(doc.body as unknown as Scope, registry);

    let received = false;
    target.addEventListener("insular:message", () => {
      received = true;
    });

    const event = keyEvent(eventType, key, { ...init, cancelable: true });
    input.dispatchEvent(event);

    assertEquals(received, actionFires);
    assertEquals(
      (event as unknown as MockEvent).defaultPrevented,
      defaultPrevented,
    );
  },
);

test.each([
  {
    name: "prevent-default",
    modifier: "prevent-default",
    assert: (event: MockEvent) => event.defaultPrevented,
  },
  {
    name: "stop-propagation",
    modifier: "stop-propagation",
    assert: (event: MockEvent) => event.stopped,
  },
  {
    name: "stop-immediate-propagation",
    modifier: "stop-immediate-propagation",
    assert: (event: MockEvent) => event.stoppedImmediate,
  },
])("mount applies modifier: $name", ({ modifier, assert: check }) => {
  const doc = setup();
  const button = doc.createElement("button");
  button.setAttribute(...saltAttr("click", { m: [modifier], f: [], a: [] }));
  doc.body.appendChild(button);

  mount(doc.body as unknown as Scope, registry);

  const event = new MockEvent("click", { cancelable: true, bubbles: true });
  button.dispatchEvent(event as unknown as Event);

  assertEquals(check(event), true);
});

test("mount replaces handlers on remount and removes them when binding is gone", () => {
  const doc = setup();
  const { registry: custom, actions } = recordingRegistry();
  const button = doc.createElement("button");
  button.setAttribute(
    ...saltAttr("click", { m: [], f: [], a: ["record", "first"] }),
  );
  doc.body.appendChild(button);

  mount(doc.body as unknown as Scope, custom);
  button.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(actions, [{ name: "record", args: ["first"] }]);

  button.setAttribute(
    ...saltAttr("click", { m: [], f: [], a: ["record", "second"] }),
  );
  mount(doc.body as unknown as Scope, custom);
  button.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(actions, [
    { name: "record", args: ["first"] },
    { name: "record", args: ["second"] },
  ]);

  button.removeAttribute("data-insular-salt-click");
  mount(doc.body as unknown as Scope, custom);
  button.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(actions.length, 2);
});

test("mount skips bindings inside islands without errors", () => {
  const doc = setup();
  const { registry: custom, actions } = recordingRegistry();
  const island = doc.createElement("div");
  island.setAttribute("data-insular-island", "demo");
  const islandButton = doc.createElement("button");
  islandButton.setAttribute(...saltAttr("click", { a: ["record", "island"] }));
  const nestedButton = doc.createElement("button");
  nestedButton.setAttribute(...saltAttr("click", { a: ["record", "nested"] }));
  const htmlButton = doc.createElement("button");
  htmlButton.setAttribute(
    ...saltAttr("click", { m: [], f: [], a: ["record", "inside-html"] }),
  );
  islandButton.appendChild(nestedButton);
  islandButton.appendChild(htmlButton);
  island.appendChild(islandButton);
  doc.body.appendChild(island);
  const outsideButton = doc.createElement("button");
  outsideButton.setAttribute(
    ...saltAttr("click", { m: [], f: [], a: ["record", "outside"] }),
  );
  doc.body.appendChild(outsideButton);

  const captured = captureConsoleError(() => {
    mount(doc.body as unknown as Scope, custom);
  });
  islandButton.dispatchEvent(new Event("click", { bubbles: true }));
  nestedButton.dispatchEvent(new Event("click", { bubbles: true }));
  htmlButton.dispatchEvent(new Event("click", { bubbles: true }));
  outsideButton.dispatchEvent(new Event("click", { bubbles: true }));

  assertEquals(captured.errors, []);
  assertEquals(actions, [
    { name: "record", args: ["inside-html"] },
    { name: "record", args: ["outside"] },
  ]);
});

test("mount falls back to attributes when getAttributeNames is missing", () => {
  const doc = setup();
  const { registry: custom, actions } = recordingRegistry();
  const button = doc.createElement("button");
  button.setAttribute("class", "trigger");
  button.setAttribute(...saltAttr("click", { m: [], f: [], a: ["record"] }));
  Object.defineProperty(button, "getAttributeNames", {
    value: undefined,
    configurable: true,
  });
  doc.body.appendChild(button);

  mount(doc.body as unknown as Scope, custom);
  button.dispatchEvent(new Event("click", { bubbles: true }));

  assertEquals(actions, [{ name: "record", args: [] }]);
});

test.each([
  {
    name: "default document scope",
    mountWith: (doc: MockDocument) => {
      void doc;
      mountAll();
    },
  },
  {
    name: "explicit scope",
    mountWith: (doc: MockDocument) => {
      mountAll(doc.body as unknown as Scope);
    },
  },
])("mountAll mounts the built-in registry: $name", ({ mountWith }) => {
  const doc = setup();
  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);
  const button = doc.createElement("button");
  button.setAttribute(
    ...saltAttr("click", { m: [], f: [], a: ["toggle", ".panel", "open"] }),
  );
  doc.body.appendChild(button);

  mountWith(doc);
  button.dispatchEvent(new Event("click", { bubbles: true }));

  assertEquals(panel.classList.contains("open"), true);
});

test.each([
  "toggle",
  "show",
  "hide",
  "add-class",
  "remove-class",
  "set-attr",
  "set-url",
  "toggle-exclusive",
  "send",
  "get",
  "post",
  "request",
  "get-component",
  "post-component",
  "put-component",
])("built-in registry exposes action %s", (name) => {
  assertEquals(typeof registry.actions[name], "function");
});

test.each([
  "prevent-default",
  "stop-propagation",
  "stop-immediate-propagation",
])("built-in registry exposes modifier %s", (name) => {
  assertEquals(typeof registry.modifiers[name], "function");
});
