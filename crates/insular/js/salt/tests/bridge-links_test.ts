/**
 * Tests for the salt bridge-links link/form interception layer.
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
import { mountBridgeLinks, parseBridgeConfig } from "../src/bridge-links.ts";

class MockFormData {
  constructor(readonly element: MockElement) {}
}

class MockHTMLFormElement extends MockElement {
  constructor() {
    super("form");
  }
}

function setup(): MockDocument {
  const doc = new MockDocument();
  const globals = globalThis as unknown as Record<string, unknown>;
  globals.document = doc;
  globals.location = { href: "http://localhost/" };
  globals.Event = MockEvent;
  globals.CustomEvent = MockCustomEvent;
  globals.Element = MockElement;
  globals.FormData = MockFormData;
  globals.HTMLFormElement = MockHTMLFormElement;
  return doc;
}

function mockFormDataWithFields(fields: Array<[string, unknown]>): void {
  class MockFormDataWithFields extends MockFormData {
    forEach(callback: (value: unknown, key: string) => void): void {
      for (const [key, value] of fields) {
        callback(value, key);
      }
    }
  }

  (globalThis as unknown as Record<string, unknown>).FormData =
    MockFormDataWithFields;
}

type FetchCall = {
  url: string;
  init: RequestInit;
  headers: Record<string, string>;
};

function mockFetch(
  response: { ok: boolean; text: string; status?: number } = {
    ok: true,
    text: "<p>next</p>",
  },
): FetchCall[] {
  const calls: FetchCall[] = [];

  (globalThis as unknown as Record<string, unknown>).fetch = (
    url: string,
    init: RequestInit,
  ) => {
    const headers = (init.headers as Record<string, string> | undefined) ?? {};
    calls.push({ url, init, headers });

    if (!response.ok) {
      return Promise.resolve({
        ok: false,
        status: response.status ?? 500,
        text: () => Promise.resolve(response.text),
      });
    }

    return Promise.resolve({
      ok: true,
      text: () => Promise.resolve(response.text),
    });
  };

  return calls;
}

function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

function clickEvent(
  target: MockElement,
  init: Record<string, unknown> = {},
): Event {
  const event = new MockEvent("click", { bubbles: true, cancelable: true });
  event.currentTarget = target as unknown as EventTarget;
  Object.assign(event, { button: 0 }, init);
  return event as unknown as Event;
}

function submitEvent(target: MockElement): Event {
  const event = new MockEvent("submit", { bubbles: true, cancelable: true });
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

type HistoryCall = { kind: "push" | "replace"; state: unknown; url: string };

function installHistory(options: { url?: string; state?: unknown } = {}): {
  calls: HistoryCall[];
  state: unknown;
  restore: () => void;
} {
  const calls: HistoryCall[] = [];
  const globals = globalThis as unknown as Record<string, unknown>;
  const location = { href: options.url ?? "http://localhost/" };
  const fake: {
    state: unknown;
    pushState(nextState: unknown, title: string, url: string): void;
    replaceState(nextState: unknown, title: string, url: string): void;
  } = {
    state: options.state ?? null,
    pushState(nextState: unknown, _title: string, url: string) {
      calls.push({ kind: "push", state: nextState, url });
      fake.state = nextState;
      location.href = new URL(url, location.href).href;
    },
    replaceState(nextState: unknown, _title: string, url: string) {
      calls.push({ kind: "replace", state: nextState, url });
      fake.state = nextState;
      location.href = new URL(url, location.href).href;
    },
  };
  const hadHistory = Object.prototype.hasOwnProperty.call(globals, "history");
  const previousHistory = globals.history;
  const previousLocation = globals.location;
  globals.history = fake;
  globals.location = location;

  return {
    calls,
    get state() {
      return fake.state;
    },
    restore() {
      if (hadHistory) globals.history = previousHistory;
      else Reflect.deleteProperty(globals, "history");
      globals.location = previousLocation;
    },
  };
}

function installWindow(): {
  dispatchPopState: () => void;
  restore: () => void;
} {
  const listeners: Array<(event: Event) => void> = [];
  const fakeWindow = {
    addEventListener(type: string, listener: (event: Event) => void) {
      if (type === "popstate") listeners.push(listener);
    },
  };
  const globals = globalThis as unknown as Record<string, unknown>;
  const hadWindow = Object.prototype.hasOwnProperty.call(globals, "window");
  const previousWindow = globals.window;
  globals.window = fakeWindow;

  return {
    dispatchPopState() {
      const event = new MockEvent("popstate");
      for (const listener of listeners) listener(event);
    },
    restore() {
      if (hadWindow) globals.window = previousWindow;
      else Reflect.deleteProperty(globals, "window");
    },
  };
}

type BridgeConfigCase = {
  name: string;
  raw: string | null;
  ok: boolean;
  value?: unknown;
  errorEquals?: string;
};

const bridgeConfigCases: BridgeConfigCase[] = [
  { name: "absent config", raw: null, ok: true, value: {} },
  { name: "empty config", raw: "", ok: true, value: {} },
  { name: "empty object", raw: "{}", ok: true, value: {} },
  {
    name: "target only",
    raw: JSON.stringify({ target: "#panel" }),
    ok: true,
    value: { target: "#panel" },
  },
  {
    name: "swap only",
    raw: JSON.stringify({ swap: "append" }),
    ok: true,
    value: { swap: "append" },
  },
  {
    name: "valid target and swap",
    raw: JSON.stringify({ target: "#panel", swap: "append" }),
    ok: true,
    value: { target: "#panel", swap: "append" },
  },
  {
    name: "extra fields are ignored",
    raw: JSON.stringify({ target: "#panel", extra: 1 }),
    ok: true,
    value: { target: "#panel" },
  },
  { name: "malformed JSON", raw: "{", ok: false },
  { name: "whitespace only", raw: " ", ok: false },
  {
    name: "array JSON",
    raw: "[]",
    ok: false,
    errorEquals: "not an object",
  },
  {
    name: "null JSON",
    raw: "null",
    ok: false,
    errorEquals: "not an object",
  },
  {
    name: "number JSON",
    raw: "1",
    ok: false,
    errorEquals: "not an object",
  },
  {
    name: "boolean JSON",
    raw: "true",
    ok: false,
    errorEquals: "not an object",
  },
  {
    name: "string JSON",
    raw: '"x"',
    ok: false,
    errorEquals: "not an object",
  },
  {
    name: "target number",
    raw: JSON.stringify({ target: 1 }),
    ok: false,
    errorEquals: "invalid target",
  },
  {
    name: "target null",
    raw: JSON.stringify({ target: null }),
    ok: false,
    errorEquals: "invalid target",
  },
  {
    name: "target string array",
    raw: JSON.stringify({ target: ["#a", "#b"] }),
    ok: true,
    value: { target: ["#a", "#b"] },
  },
  {
    name: "empty target array",
    raw: JSON.stringify({ target: [] }),
    ok: true,
    value: { target: [] },
  },
  {
    name: "target array with number",
    raw: JSON.stringify({ target: ["#a", 1] }),
    ok: false,
    errorEquals: "invalid target",
  },
  {
    name: "target array with null",
    raw: JSON.stringify({ target: [null] }),
    ok: false,
    errorEquals: "invalid target",
  },
  {
    name: "target string array with wrong swap",
    raw: JSON.stringify({ target: ["#a"], swap: 1 }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "swap array",
    raw: JSON.stringify({ swap: [] }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "swap number",
    raw: JSON.stringify({ swap: 1 }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "both fields wrong",
    raw: JSON.stringify({ target: 1, swap: [] }),
    ok: false,
    errorEquals: "invalid target; invalid swap",
  },
  {
    name: "history push",
    raw: JSON.stringify({ history: "push" }),
    ok: true,
    value: { history: "push" },
  },
  {
    name: "history replace",
    raw: JSON.stringify({ history: "replace" }),
    ok: true,
    value: { history: "replace" },
  },
  {
    name: "history none",
    raw: JSON.stringify({ history: "none" }),
    ok: true,
    value: { history: "none" },
  },
  {
    name: "target swap and history",
    raw: JSON.stringify({
      target: "#panel",
      swap: "append",
      history: "replace",
    }),
    ok: true,
    value: { target: "#panel", swap: "append", history: "replace" },
  },
  {
    name: "history unknown string",
    raw: JSON.stringify({ history: "back" }),
    ok: false,
    errorEquals: "invalid history",
  },
  {
    name: "history number",
    raw: JSON.stringify({ history: 1 }),
    ok: false,
    errorEquals: "invalid history",
  },
  {
    name: "history null",
    raw: JSON.stringify({ history: null }),
    ok: false,
    errorEquals: "invalid history",
  },
  {
    name: "history array",
    raw: JSON.stringify({ history: [] }),
    ok: false,
    errorEquals: "invalid history",
  },
  {
    name: "all three fields wrong",
    raw: JSON.stringify({ target: 1, swap: [], history: "back" }),
    ok: false,
    errorEquals: "invalid target; invalid swap; invalid history",
  },
];

test.each(bridgeConfigCases)("parseBridgeConfig handles $name", (testCase) => {
  const result = parseBridgeConfig(testCase.raw);

  assertEquals(result.ok, testCase.ok, testCase.name);

  if (result.ok) {
    assertEquals(result.value, testCase.value, testCase.name);
    return;
  }

  assert(result.error.length > 0, testCase.name);

  if (testCase.errorEquals !== undefined) {
    assertEquals(result.error, testCase.errorEquals, testCase.name);
  }
});

type IgnoredClickCase = {
  name: string;
  init: Record<string, unknown>;
  prePrevented?: boolean;
  expectedPrevented: boolean;
};

const ignoredClickCases: IgnoredClickCase[] = [
  {
    name: "non-left button",
    init: { button: 1 },
    expectedPrevented: false,
  },
  {
    name: "right button",
    init: { button: 2 },
    expectedPrevented: false,
  },
  {
    name: "meta key",
    init: { metaKey: true },
    expectedPrevented: false,
  },
  {
    name: "ctrl key",
    init: { ctrlKey: true },
    expectedPrevented: false,
  },
  {
    name: "shift key",
    init: { shiftKey: true },
    expectedPrevented: false,
  },
  {
    name: "alt key",
    init: { altKey: true },
    expectedPrevented: false,
  },
  {
    name: "already default prevented",
    init: {},
    prePrevented: true,
    expectedPrevented: true,
  },
];

test.each(ignoredClickCases)(
  "mountBridgeLinks ignores click: $name",
  async ({ init, prePrevented, expectedPrevented }) => {
    const doc = setup();
    const calls = mockFetch();

    const link = doc.createElement("a");
    link.setAttribute("href", "/next");
    link.setAttribute("data-insular-bridge-link", "");
    doc.body.appendChild(link);

    mountBridgeLinks(doc as unknown as ParentNode);
    const event = clickEvent(link, init);

    if (prePrevented) {
      event.preventDefault();
    }

    link.dispatchEvent(event);
    await flush();

    assertEquals(calls.length, 0);
    assertEquals(event.defaultPrevented, expectedPrevented);
  },
);

test.each([
  { name: "different origin", href: "https://example.com/" },
  { name: "protocol-relative other origin", href: "//other.example/path" },
  { name: "different port", href: "http://localhost:8080/x" },
  { name: "different scheme", href: "https://localhost/x" },
  { name: "javascript URL", href: "javascript:alert(1)" },
  { name: "data URL", href: "data:text/html,<p>x</p>" },
])("mountBridgeLinks ignores cross-origin link: $name", async ({ href }) => {
  const doc = setup();
  const calls = mockFetch();

  const link = doc.createElement("a");
  link.setAttribute("href", href);
  link.setAttribute("data-insular-bridge-link", "");
  doc.body.appendChild(link);

  mountBridgeLinks(doc as unknown as ParentNode);
  const event = clickEvent(link);
  link.dispatchEvent(event);
  await flush();

  assertEquals(calls.length, 0);
  assertEquals(event.defaultPrevented, false);
});

type LinkClickCase = {
  name: string;
  href: string | null;
  config: string;
  expectedUrl: string;
  assertionTarget: "body" | "panel" | "link";
  expectedHtml: string;
};

const linkClickCases: LinkClickCase[] = [
  {
    name: "defaults to document target and innerHTML swap",
    href: "/next",
    config: "",
    expectedUrl: "http://localhost/next",
    assertionTarget: "body",
    expectedHtml: "<p>next</p>",
  },
  {
    name: "missing href resolves to the current location",
    href: null,
    config: "",
    expectedUrl: "http://localhost/",
    assertionTarget: "body",
    expectedHtml: "<p>next</p>",
  },
  {
    name: "configured panel target",
    href: "/next",
    config: JSON.stringify({ target: "#panel", swap: "innerHTML" }),
    expectedUrl: "http://localhost/next",
    assertionTarget: "panel",
    expectedHtml: "<p>next</p>",
  },
  {
    name: "configured panel append swap",
    href: "/next",
    config: JSON.stringify({ target: "#panel", swap: "append" }),
    expectedUrl: "http://localhost/next",
    assertionTarget: "panel",
    expectedHtml: "<span>old</span><p>next</p>",
  },
  {
    name: "configured panel prepend swap",
    href: "/next",
    config: JSON.stringify({ target: "#panel", swap: "prepend" }),
    expectedUrl: "http://localhost/next",
    assertionTarget: "panel",
    expectedHtml: "<p>next</p><span>old</span>",
  },
  {
    name: "configured panel none swap",
    href: "/next",
    config: JSON.stringify({ target: "#panel", swap: "none" }),
    expectedUrl: "http://localhost/next",
    assertionTarget: "panel",
    expectedHtml: "<span>old</span>",
  },
  {
    name: "missing target selector leaves panel unchanged",
    href: "/next",
    config: JSON.stringify({ target: "#missing" }),
    expectedUrl: "http://localhost/next",
    assertionTarget: "panel",
    expectedHtml: "<span>old</span>",
  },
  {
    name: "self target swaps the link itself",
    href: "/next",
    config: JSON.stringify({ target: "self" }),
    expectedUrl: "http://localhost/next",
    assertionTarget: "link",
    expectedHtml: "<p>next</p>",
  },
];

test.each(linkClickCases)(
  "mountBridgeLinks intercepts link: $name",
  async (testCase) => {
    const doc = setup();
    const calls = mockFetch({ ok: true, text: "<p>next</p>" });

    const panel = doc.createElement("div");
    panel.setAttribute("id", "panel");
    panel.innerHTML = "<span>old</span>";
    doc.body.appendChild(panel);

    const link = doc.createElement("a");
    if (testCase.href !== null) {
      link.setAttribute("href", testCase.href);
    }
    link.setAttribute("data-insular-bridge-link", testCase.config);
    doc.body.appendChild(link);

    mountBridgeLinks(doc as unknown as ParentNode);
    const event = clickEvent(link);
    link.dispatchEvent(event);
    await flush();

    assertEquals(calls.length, 1);
    assertEquals(calls[0].url, testCase.expectedUrl);
    assertEquals(calls[0].init.method, "GET");
    assertEquals(calls[0].headers["X-Insular-Bridge"], "1");
    assertEquals(event.defaultPrevented, true);

    if (testCase.assertionTarget === "body") {
      assertEquals(doc.body.innerHTML, testCase.expectedHtml);
      return;
    }

    if (testCase.assertionTarget === "link") {
      assertEquals(link.innerHTML, testCase.expectedHtml);
      return;
    }

    assertEquals(panel.innerHTML, testCase.expectedHtml);
  },
);

test("mountBridgeLinks swaps into every target from an array config", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>next</p>" });

  const panels: MockElement[] = [];
  for (const id of ["one", "two"]) {
    const panel = doc.createElement("div");
    panel.setAttribute("id", id);
    panel.innerHTML = "<span>old</span>";
    doc.body.appendChild(panel);
    panels.push(panel);
  }

  const link = doc.createElement("a");
  link.setAttribute("href", "/next");
  link.setAttribute(
    "data-insular-bridge-link",
    JSON.stringify({ target: ["#one", "#two"] }),
  );
  doc.body.appendChild(link);

  mountBridgeLinks(doc as unknown as ParentNode);
  link.dispatchEvent(clickEvent(link));
  await flush();

  assertEquals(calls.length, 1);
  assertEquals(
    panels.map((panel) => panel.innerHTML),
    ["<p>next</p>", "<p>next</p>"],
  );
});

test.each([
  { name: "malformed JSON", raw: "{", errorIncludes: "bridge-link" },
  {
    name: "wrong target type",
    raw: JSON.stringify({ target: 1 }),
    errorIncludes: "invalid target",
  },
  {
    name: "wrong swap type",
    raw: JSON.stringify({ swap: [] }),
    errorIncludes: "invalid swap",
  },
  {
    name: "wrong history value",
    raw: JSON.stringify({ history: "back" }),
    errorIncludes: "invalid history",
  },
])(
  "mountBridgeLinks reports link config error: $name",
  async ({ raw, errorIncludes }) => {
    const doc = setup();
    const calls = mockFetch({ ok: true, text: "<p>next</p>" });

    const link = doc.createElement("a");
    link.setAttribute("href", "/next");
    link.setAttribute("data-insular-bridge-link", raw);
    doc.body.appendChild(link);

    mountBridgeLinks(doc as unknown as ParentNode);

    const { errors } = captureConsoleError(() => {
      link.dispatchEvent(clickEvent(link));
    });
    await flush();

    assertEquals(calls.length, 1);
    assertEquals(calls[0].url, "http://localhost/next");
    assertEquals(errors.length, 1);
    assert(
      errors[0].includes(errorIncludes),
      `expected ${errorIncludes} in ${errors[0]}`,
    );
    assertEquals(doc.body.innerHTML, "<p>next</p>");
  },
);

test.each([
  { name: "unclosed IPv6 host", href: "http://[" },
  { name: "missing host", href: "http://" },
])("mountBridgeLinks ignores malformed link href: $name", async ({ href }) => {
  const doc = setup();
  const calls = mockFetch();

  const link = doc.createElement("a");
  link.setAttribute("href", href);
  link.setAttribute("data-insular-bridge-link", "");
  doc.body.appendChild(link);

  mountBridgeLinks(doc as unknown as ParentNode);
  const event = clickEvent(link);
  link.dispatchEvent(event);
  await flush();

  assertEquals(calls.length, 0);
  assertEquals(event.defaultPrevented, false);
});

test.each([
  { name: "unclosed IPv6 host", action: "http://[" },
  { name: "missing host", action: "http://" },
])(
  "mountBridgeLinks ignores malformed form action: $name",
  async ({ action }) => {
    const doc = setup();
    const calls = mockFetch();

    const form = new MockHTMLFormElement();
    form.setAttribute("action", action);
    form.setAttribute("method", "post");
    form.setAttribute("data-insular-bridge-form", "");
    doc.body.appendChild(form);

    mountBridgeLinks(doc as unknown as ParentNode);
    const event = submitEvent(form);
    form.dispatchEvent(event);
    await flush();

    assertEquals(calls.length, 0);
    assertEquals(event.defaultPrevented, false);
  },
);

test.each([
  {
    name: "link with relative href",
    kind: "link" as const,
    href: "/next",
    action: null,
    expectedUrl: "http://localhost/next",
  },
  {
    name: "link without href",
    kind: "link" as const,
    href: null,
    action: null,
    expectedUrl: "http://localhost/",
  },
  {
    name: "form with action",
    kind: "form" as const,
    href: null,
    action: "/api",
    expectedUrl: "http://localhost/api",
  },
])(
  "mountBridgeLinks falls back when location is missing: $name",
  async (testCase) => {
    const doc = setup();
    Reflect.deleteProperty(globalThis, "location");
    const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

    if (testCase.kind === "link") {
      const link = doc.createElement("a");
      if (testCase.href !== null) {
        link.setAttribute("href", testCase.href);
      }
      link.setAttribute("data-insular-bridge-link", "");
      doc.body.appendChild(link);

      mountBridgeLinks(doc as unknown as ParentNode);
      link.dispatchEvent(clickEvent(link));
    } else {
      const form = new MockHTMLFormElement();
      if (testCase.action !== null) {
        form.setAttribute("action", testCase.action);
      }
      form.setAttribute("method", "post");
      form.setAttribute("data-insular-bridge-form", "");
      doc.body.appendChild(form);

      mountBridgeLinks(doc as unknown as ParentNode);
      form.dispatchEvent(submitEvent(form));
    }

    await flush();

    assertEquals(calls.length, 1);
    assertEquals(calls[0].url, testCase.expectedUrl);
  },
);

test("mountBridgeLinks defaults to the global document", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>next</p>" });

  const link = doc.createElement("a");
  link.setAttribute("href", "/next");
  link.setAttribute("data-insular-bridge-link", "");
  doc.body.appendChild(link);

  mountBridgeLinks();
  link.dispatchEvent(clickEvent(link));
  await flush();

  assertEquals(calls.length, 1);
  assertEquals(doc.body.innerHTML, "<p>next</p>");
});

type FormCase = {
  name: string;
  action: string | null;
  method: string | null;
  config: string;
  fields?: Array<[string, unknown]>;
  expectedUrl: string;
  expectedMethod: string;
  expectedBody: "form" | "none";
  assertionTarget: "body" | "panel";
  expectedHtml: string;
};

const formCases: FormCase[] = [
  {
    name: "default GET serializes fields",
    action: "/search",
    method: null,
    config: "",
    fields: [
      ["name", "Ada"],
      ["message", "hello world"],
    ],
    expectedUrl: "http://localhost/search?name=Ada&message=hello+world",
    expectedMethod: "GET",
    expectedBody: "none",
    assertionTarget: "body",
    expectedHtml: "<p>ok</p>",
  },
  {
    name: "lowercase get method replaces existing query",
    action: "/search?old=1",
    method: "get",
    config: "",
    fields: [["name", "Ada"]],
    expectedUrl: "http://localhost/search?name=Ada",
    expectedMethod: "GET",
    expectedBody: "none",
    assertionTarget: "body",
    expectedHtml: "<p>ok</p>",
  },
  {
    name: "GET with no fields has no query string",
    action: "/search",
    method: null,
    config: "",
    fields: [],
    expectedUrl: "http://localhost/search",
    expectedMethod: "GET",
    expectedBody: "none",
    assertionTarget: "body",
    expectedHtml: "<p>ok</p>",
  },
  {
    name: "GET uses file-like value name",
    action: "/upload",
    method: "get",
    config: "",
    fields: [["file", { name: "file.txt" }]],
    expectedUrl: "http://localhost/upload?file=file.txt",
    expectedMethod: "GET",
    expectedBody: "none",
    assertionTarget: "body",
    expectedHtml: "<p>ok</p>",
  },
  {
    name: "GET with missing action resolves current location",
    action: null,
    method: null,
    config: "",
    fields: [["q", "x"]],
    expectedUrl: "http://localhost/?q=x",
    expectedMethod: "GET",
    expectedBody: "none",
    assertionTarget: "body",
    expectedHtml: "<p>ok</p>",
  },
  {
    name: "lowercase post method sends FormData",
    action: "/api/contact",
    method: "post",
    config: "",
    expectedUrl: "http://localhost/api/contact",
    expectedMethod: "POST",
    expectedBody: "form",
    assertionTarget: "body",
    expectedHtml: "<p>ok</p>",
  },
  {
    name: "put method sends FormData",
    action: "/api/item",
    method: "put",
    config: "",
    expectedUrl: "http://localhost/api/item",
    expectedMethod: "PUT",
    expectedBody: "form",
    assertionTarget: "body",
    expectedHtml: "<p>ok</p>",
  },
  {
    name: "configured target and swap",
    action: "/api",
    method: "post",
    config: JSON.stringify({ target: "#panel", swap: "append" }),
    expectedUrl: "http://localhost/api",
    expectedMethod: "POST",
    expectedBody: "form",
    assertionTarget: "panel",
    expectedHtml: "<span>old</span><p>ok</p>",
  },
];

test.each(formCases)(
  "mountBridgeLinks intercepts form: $name",
  async (testCase) => {
    const doc = setup();
    const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

    const panel = doc.createElement("div");
    panel.setAttribute("id", "panel");
    panel.innerHTML = "<span>old</span>";
    doc.body.appendChild(panel);

    const form = new MockHTMLFormElement();
    if (testCase.action !== null) {
      form.setAttribute("action", testCase.action);
    }
    if (testCase.method !== null) {
      form.setAttribute("method", testCase.method);
    }
    form.setAttribute("data-insular-bridge-form", testCase.config);
    doc.body.appendChild(form);

    if (testCase.fields !== undefined) {
      mockFormDataWithFields(testCase.fields);
    }

    mountBridgeLinks(doc as unknown as ParentNode);
    const event = submitEvent(form);
    form.dispatchEvent(event);
    await flush();

    assertEquals(calls.length, 1);
    assertEquals(calls[0].url, testCase.expectedUrl);
    assertEquals(calls[0].init.method, testCase.expectedMethod);
    assertEquals(
      calls[0].init.body instanceof MockFormData,
      testCase.expectedBody === "form",
    );

    if (testCase.expectedBody === "none") {
      assertEquals(calls[0].init.body, null);
    }

    assertEquals(event.defaultPrevented, true);

    if (testCase.assertionTarget === "panel") {
      assertEquals(panel.innerHTML, testCase.expectedHtml);
      return;
    }

    assertEquals(doc.body.innerHTML, testCase.expectedHtml);
  },
);

test.each([
  { name: "malformed JSON", raw: "{", errorIncludes: "bridge-form" },
  {
    name: "wrong target type",
    raw: JSON.stringify({ target: 1 }),
    errorIncludes: "invalid target",
  },
  {
    name: "wrong swap type",
    raw: JSON.stringify({ swap: [] }),
    errorIncludes: "invalid swap",
  },
  {
    name: "wrong history value",
    raw: JSON.stringify({ history: "back" }),
    errorIncludes: "invalid history",
  },
])(
  "mountBridgeLinks reports form config error: $name",
  async ({ raw, errorIncludes }) => {
    const doc = setup();
    const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

    const form = new MockHTMLFormElement();
    form.setAttribute("action", "/api");
    form.setAttribute("method", "post");
    form.setAttribute("data-insular-bridge-form", raw);
    doc.body.appendChild(form);

    mountBridgeLinks(doc as unknown as ParentNode);

    const { errors } = captureConsoleError(() => {
      form.dispatchEvent(submitEvent(form));
    });
    await flush();

    assertEquals(calls.length, 1);
    assertEquals(calls[0].url, "http://localhost/api");
    assertEquals(errors.length, 1);
    assert(
      errors[0].includes(errorIncludes),
      `expected ${errorIncludes} in ${errors[0]}`,
    );
    assertEquals(doc.body.innerHTML, "<p>ok</p>");
  },
);

test("mountBridgeLinks ignores already prevented form submits", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

  const form = new MockHTMLFormElement();
  form.setAttribute("action", "/api");
  form.setAttribute("method", "post");
  form.setAttribute("data-insular-bridge-form", "");
  doc.body.appendChild(form);

  mountBridgeLinks(doc as unknown as ParentNode);
  const event = submitEvent(form);
  event.preventDefault();
  form.dispatchEvent(event);
  await flush();

  assertEquals(calls.length, 0);
  assertEquals(event.defaultPrevented, true);
});

test("mountBridgeLinks pushes the link URL after a successful swap", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>next</p>" });
  const history = installHistory();

  try {
    const link = doc.createElement("a");
    link.setAttribute("href", "/next");
    link.setAttribute("data-insular-bridge-link", "");
    doc.body.appendChild(link);

    mountBridgeLinks(doc as unknown as ParentNode);
    link.dispatchEvent(clickEvent(link));
    await flush();

    assertEquals(calls.length, 1);
    assertEquals(history.calls.length, 1);
    assertEquals(history.calls[0].kind, "push");
    assertEquals(history.calls[0].url, "http://localhost/next");
    const state = history.calls[0].state as {
      insularBridge?: { target?: unknown; swap?: unknown };
    };
    assertEquals(state.insularBridge, {
      target: "document",
      swap: "innerHTML",
    });
    assertEquals(
      (globalThis as unknown as { location: { href: string } }).location.href,
      "http://localhost/next",
    );
  } finally {
    history.restore();
  }
});

test.each([
  {
    name: "link replace",
    kind: "link" as const,
    config: {
      target: "#panel",
      swap: "append",
      history: "replace",
    },
    expectedKind: "replace" as const,
    expectedUrl: "http://localhost/next",
    expectedTarget: "#panel",
    expectedSwap: "append",
    expectedPanel: "<span>old</span><p>next</p>",
  },
  {
    name: "link none",
    kind: "link" as const,
    config: { history: "none" },
    expectedKind: null,
    expectedUrl: "http://localhost/",
    expectedTarget: undefined,
    expectedSwap: undefined,
    expectedPanel: "<span>old</span>",
  },
  {
    name: "form default none",
    kind: "form" as const,
    config: {},
    expectedKind: null,
    expectedUrl: "http://localhost/",
    expectedTarget: undefined,
    expectedSwap: undefined,
    expectedPanel: "<span>old</span>",
  },
  {
    name: "form push",
    kind: "form" as const,
    config: { target: "#panel", swap: "innerHTML", history: "push" },
    expectedKind: "push" as const,
    expectedUrl: "http://localhost/api",
    expectedTarget: "#panel",
    expectedSwap: "innerHTML",
    expectedPanel: "<p>next</p>",
  },
  {
    name: "form replace",
    kind: "form" as const,
    config: { history: "replace" },
    expectedKind: "replace" as const,
    expectedUrl: "http://localhost/api",
    expectedTarget: "document",
    expectedSwap: "innerHTML",
    expectedPanel: "<span>old</span>",
  },
])("mountBridgeLinks updates history: $name", async (testCase) => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>next</p>" });
  const history = installHistory();

  try {
    const panel = doc.createElement("div");
    panel.setAttribute("id", "panel");
    panel.innerHTML = "<span>old</span>";
    doc.body.appendChild(panel);

    let event: Event;

    if (testCase.kind === "link") {
      const link = doc.createElement("a");
      link.setAttribute("href", "/next");
      link.setAttribute(
        "data-insular-bridge-link",
        JSON.stringify(testCase.config),
      );
      doc.body.appendChild(link);
      mountBridgeLinks(doc as unknown as ParentNode);
      event = clickEvent(link);
      link.dispatchEvent(event);
    } else {
      const form = new MockHTMLFormElement();
      form.setAttribute("action", "/api");
      form.setAttribute("method", "post");
      form.setAttribute(
        "data-insular-bridge-form",
        JSON.stringify(testCase.config),
      );
      doc.body.appendChild(form);
      mountBridgeLinks(doc as unknown as ParentNode);
      event = submitEvent(form);
      form.dispatchEvent(event);
    }

    await flush();

    assertEquals(calls.length, 1);
    assertEquals(event.defaultPrevented, true);

    if (testCase.expectedKind === null) {
      assertEquals(history.calls, []);
      assertEquals(
        (globalThis as unknown as { location: { href: string } }).location.href,
        testCase.expectedUrl,
      );
    } else {
      assertEquals(history.calls.length, 1);
      assertEquals(history.calls[0].kind, testCase.expectedKind);
      assertEquals(history.calls[0].url, testCase.expectedUrl);
      const state = history.calls[0].state as {
        insularBridge?: { target?: unknown; swap?: unknown };
      };
      assertEquals(state.insularBridge, {
        target: testCase.expectedTarget,
        swap: testCase.expectedSwap,
      });
    }

    if (testCase.expectedPanel !== "<span>old</span>") {
      assertEquals(panel.innerHTML, testCase.expectedPanel);
    }
  } finally {
    history.restore();
  }
});

test.each(["push", "replace"] as const)(
  "mountBridgeLinks leaves the URL untouched when a %s request fails",
  async (mode) => {
    const doc = setup();
    mockFetch({ ok: false, status: 500, text: "" });
    const history = installHistory();

    try {
      const link = doc.createElement("a");
      link.setAttribute("href", "/next");
      link.setAttribute(
        "data-insular-bridge-link",
        JSON.stringify({ history: mode }),
      );
      doc.body.appendChild(link);

      mountBridgeLinks(doc as unknown as ParentNode);
      link.dispatchEvent(clickEvent(link));
      await flush();

      assertEquals(history.calls, []);
      assertEquals(
        (globalThis as unknown as { location: { href: string } }).location.href,
        "http://localhost/",
      );
    } finally {
      history.restore();
    }
  },
);

test("mountBridgeLinks re-requests the current URL on popstate", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>back</p>" });
  const window = installWindow();

  try {
    const panel = doc.createElement("div");
    panel.setAttribute("id", "panel");
    panel.innerHTML = "<span>old</span>";
    doc.body.appendChild(panel);

    mountBridgeLinks(doc as unknown as ParentNode);
    const history = installHistory({
      url: "http://localhost/back",
      state: {
        insularBridge: { target: "#panel", swap: "append" },
      },
    });

    try {
      window.dispatchPopState();
      await flush();

      assertEquals(calls.length, 1);
      assertEquals(calls[0].url, "http://localhost/back");
      assertEquals(calls[0].init.method, "GET");
      assertEquals(calls[0].headers["X-Insular-Bridge"], "1");
      assertEquals(panel.innerHTML, "<span>old</span><p>back</p>");
      assertEquals(history.calls, []);
    } finally {
      history.restore();
    }
  } finally {
    window.restore();
  }
});

test("mountBridgeLinks popstate falls back to defaults without a record", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>back</p>" });
  const history = installHistory({ url: "http://localhost/start" });
  const window = installWindow();

  try {
    mountBridgeLinks(doc as unknown as ParentNode);
    window.dispatchPopState();
    await flush();

    assertEquals(calls.length, 1);
    assertEquals(calls[0].url, "http://localhost/start");
    assertEquals(doc.body.innerHTML, "<p>back</p>");
    assertEquals(history.calls, []);
  } finally {
    history.restore();
    window.restore();
  }
});

test("mountBridgeLinks popstate reads a top-level record with partial fields", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>back</p>" });
  const history = installHistory({
    url: "http://localhost/back",
    state: { target: "#panel" },
  });
  const window = installWindow();

  try {
    const panel = doc.createElement("div");
    panel.setAttribute("id", "panel");
    panel.innerHTML = "<span>old</span>";
    doc.body.appendChild(panel);

    mountBridgeLinks(doc as unknown as ParentNode);
    window.dispatchPopState();
    await flush();

    assertEquals(calls.length, 1);
    assertEquals(panel.innerHTML, "<p>back</p>");
  } finally {
    history.restore();
    window.restore();
  }
});

test("mountBridgeLinks popstate tolerates a disappeared target", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>back</p>" });
  const history = installHistory({
    url: "http://localhost/back",
    state: {
      insularBridge: { target: "#gone", swap: "outerHTML" },
    },
  });
  const window = installWindow();

  try {
    mountBridgeLinks(doc as unknown as ParentNode);
    window.dispatchPopState();
    await flush();

    assertEquals(calls.length, 1);
    assertEquals(doc.body.innerHTML, "");
    assertEquals(history.calls, []);
  } finally {
    history.restore();
    window.restore();
  }
});

test("mountBridgeLinks installs one popstate listener per window", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>back</p>" });
  const history = installHistory({ url: "http://localhost/back" });
  const window = installWindow();

  try {
    mountBridgeLinks(doc as unknown as ParentNode);
    mountBridgeLinks(doc as unknown as ParentNode);
    window.dispatchPopState();
    await flush();

    assertEquals(calls.length, 1);
  } finally {
    history.restore();
    window.restore();
  }
});
