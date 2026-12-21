/**
 * Tests for the salt bridge-stream SSE fragment update layer.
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
import {
  mountBridgeStreams,
  parseStreamMessage,
} from "../src/bridge-stream.ts";

class MockEventSourceInstance {
  readonly url: string;
  private listeners: Map<string, ((event: Event) => void)[]> = new Map();

  constructor(url: string) {
    this.url = url;
  }

  addEventListener(type: string, handler: (event: Event) => void): void {
    const list = this.listeners.get(type) ?? [];
    list.push(handler);
    this.listeners.set(type, list);
  }

  dispatchMessage(data: unknown): void {
    const event = new MockEvent("message", {
      bubbles: false,
    }) as unknown as Event;
    Object.assign(event, { data });
    this.dispatch("message", event);
  }

  dispatchError(): void {
    this.dispatch("error", new MockEvent("error") as unknown as Event);
  }

  private dispatch(type: string, event: Event): void {
    for (const handler of this.listeners.get(type) ?? []) {
      handler(event);
    }
  }
}

class MockEventSource {
  static instances: MockEventSourceInstance[] = [];

  static reset(): void {
    MockEventSource.instances = [];
  }

  constructor(url: string) {
    const instance = new MockEventSourceInstance(url);
    MockEventSource.instances.push(instance);
    return instance as unknown as EventSource;
  }
}

function setup(): MockDocument {
  MockEventSource.reset();
  const doc = new MockDocument();
  const globals = globalThis as unknown as Record<string, unknown>;
  globals.document = doc;
  globals.Event = MockEvent;
  globals.CustomEvent = MockCustomEvent;
  globals.EventSource = MockEventSource;
  return doc;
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

type StreamMessageCase = {
  name: string;
  raw: string;
  ok: boolean;
  value?: unknown;
  errorEquals?: string;
};

const streamMessageCases: StreamMessageCase[] = [
  {
    name: "all fields",
    raw: JSON.stringify({
      target: "#panel",
      html: "<p>x</p>",
      swap: "append",
    }),
    ok: true,
    value: { target: "#panel", html: "<p>x</p>", swap: "append" },
  },
  {
    name: "empty object",
    raw: "{}",
    ok: true,
    value: {},
  },
  {
    name: "target only",
    raw: JSON.stringify({ target: "#panel" }),
    ok: true,
    value: { target: "#panel" },
  },
  {
    name: "html only",
    raw: JSON.stringify({ html: "<p>x</p>" }),
    ok: true,
    value: { html: "<p>x</p>" },
  },
  {
    name: "swap only",
    raw: JSON.stringify({ swap: "prepend" }),
    ok: true,
    value: { swap: "prepend" },
  },
  {
    name: "extra fields are ignored",
    raw: JSON.stringify({ html: "<p>x</p>", extra: 1 }),
    ok: true,
    value: { html: "<p>x</p>" },
  },
  {
    name: "hostile html string is accepted as data",
    raw: JSON.stringify({ html: "<script>alert(1)</script>" }),
    ok: true,
    value: { html: "<script>alert(1)</script>" },
  },
  { name: "malformed JSON", raw: "{", ok: false },
  { name: "empty string", raw: "", ok: false },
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
    name: "target array",
    raw: JSON.stringify({ target: [] }),
    ok: false,
    errorEquals: "invalid target",
  },
  {
    name: "target object",
    raw: JSON.stringify({ target: {} }),
    ok: false,
    errorEquals: "invalid target",
  },
  {
    name: "target boolean",
    raw: JSON.stringify({ target: false }),
    ok: false,
    errorEquals: "invalid target",
  },
  {
    name: "html number",
    raw: JSON.stringify({ html: 5 }),
    ok: false,
    errorEquals: "invalid html",
  },
  {
    name: "html null",
    raw: JSON.stringify({ html: null }),
    ok: false,
    errorEquals: "invalid html",
  },
  {
    name: "html array",
    raw: JSON.stringify({ html: [] }),
    ok: false,
    errorEquals: "invalid html",
  },
  {
    name: "html object",
    raw: JSON.stringify({ html: {} }),
    ok: false,
    errorEquals: "invalid html",
  },
  {
    name: "html boolean",
    raw: JSON.stringify({ html: false }),
    ok: false,
    errorEquals: "invalid html",
  },
  {
    name: "swap number",
    raw: JSON.stringify({ swap: 1 }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "swap null",
    raw: JSON.stringify({ swap: null }),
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
    name: "swap object",
    raw: JSON.stringify({ swap: {} }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "swap boolean",
    raw: JSON.stringify({ swap: true }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "multiple bad fields in order",
    raw: JSON.stringify({ target: 1, html: [], swap: false }),
    ok: false,
    errorEquals: "invalid target; invalid html; invalid swap",
  },
];

test.each(streamMessageCases)(
  "parseStreamMessage handles $name",
  (testCase) => {
    const result = parseStreamMessage(testCase.raw);

    assertEquals(result.ok, testCase.ok, testCase.name);

    if (result.ok) {
      assertEquals(result.value, testCase.value, testCase.name);
      return;
    }

    assert(result.error.length > 0, testCase.name);

    if (testCase.errorEquals !== undefined) {
      assertEquals(result.error, testCase.errorEquals, testCase.name);
    }
  },
);

test.each([
  {
    name: "single binding",
    urls: ["/events"],
    expectedUrls: ["/events"],
  },
  {
    name: "multiple bindings",
    urls: ["/a", "/b"],
    expectedUrls: ["/a", "/b"],
  },
  {
    name: "empty attribute is skipped",
    urls: [""],
    expectedUrls: [],
  },
])("mountBridgeStreams opens sources: $name", ({ urls, expectedUrls }) => {
  const doc = setup();

  for (const url of urls) {
    const el = doc.createElement("div");
    el.setAttribute("data-insular-bridge-stream", url);
    doc.body.appendChild(el);
  }

  mountBridgeStreams(doc as unknown as ParentNode);

  assertEquals(
    MockEventSource.instances.map((source) => source.url),
    expectedUrls,
  );
});

test("mountBridgeStreams does not duplicate bindings", () => {
  const doc = setup();

  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  doc.body.appendChild(el);

  mountBridgeStreams(doc as unknown as ParentNode);
  mountBridgeStreams(doc as unknown as ParentNode);

  assertEquals(MockEventSource.instances.length, 1);
  assertEquals(MockEventSource.instances[0].url, "/events");
});

test("mountBridgeStreams ignores error events without throwing", () => {
  const doc = setup();

  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  doc.body.appendChild(el);

  mountBridgeStreams(doc as unknown as ParentNode);
  MockEventSource.instances[0].dispatchError();

  assertEquals(MockEventSource.instances.length, 1);
});

test("mountBridgeStreams tolerates a missing EventSource API", () => {
  const doc = setup();
  (globalThis as unknown as Record<string, unknown>).EventSource = undefined;

  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  doc.body.appendChild(el);

  mountBridgeStreams(doc as unknown as ParentNode);

  assertEquals(el.innerHTML, "");
});

type StreamSwapCase = {
  name: string;
  message: Record<string, unknown>;
  expected: string;
  checkBody?: boolean;
};

const streamSwapCases: StreamSwapCase[] = [
  {
    name: "default innerHTML",
    message: { html: "<p>new</p>" },
    expected: "<p>new</p>",
  },
  {
    name: "innerHTML explicit",
    message: { html: "<p>new</p>", swap: "innerHTML" },
    expected: "<p>new</p>",
  },
  {
    name: "append",
    message: { html: "<p>new</p>", swap: "append" },
    expected: "<span>old</span><p>new</p>",
  },
  {
    name: "prepend",
    message: { html: "<p>new</p>", swap: "prepend" },
    expected: "<p>new</p><span>old</span>",
  },
  {
    name: "none",
    message: { html: "<p>new</p>", swap: "none" },
    expected: "<span>old</span>",
  },
  {
    name: "unknown swap falls back to innerHTML",
    message: { html: "<p>new</p>", swap: "bogus" },
    expected: "<p>new</p>",
  },
  {
    name: "omitted html clears target",
    message: {},
    expected: "",
  },
  {
    name: "outerHTML replaces target in document",
    message: { html: "<p>new</p>", swap: "outerHTML" },
    expected: "<p>new</p>",
    checkBody: true,
  },
];

test.each(streamSwapCases)(
  "bridge-stream swaps html: $name",
  ({ message, expected, checkBody }) => {
    const doc = setup();
    const el = doc.createElement("div");
    el.setAttribute("data-insular-bridge-stream", "/events");
    el.innerHTML = "<span>old</span>";
    doc.body.appendChild(el);

    mountBridgeStreams(doc as unknown as ParentNode);
    MockEventSource.instances[0].dispatchMessage(JSON.stringify(message));

    if (checkBody) {
      assertEquals(doc.body.innerHTML, expected);
      return;
    }

    assertEquals(el.innerHTML, expected);
  },
);

type StreamTargetCase = {
  name: string;
  target?: string;
  expectedOwner: string;
  expectedPanel: string;
  expectedItems: string[];
};

const streamTargetCases: StreamTargetCase[] = [
  {
    name: "omitted target uses owner",
    expectedOwner: "<p>new</p>",
    expectedPanel: "panel-old",
    expectedItems: ["item1-old", "item2-old"],
  },
  {
    name: "self target uses owner",
    target: "self",
    expectedOwner: "<p>new</p>",
    expectedPanel: "panel-old",
    expectedItems: ["item1-old", "item2-old"],
  },
  {
    name: "selector target updates panel",
    target: "#panel",
    expectedOwner: "owner-old",
    expectedPanel: "<p>new</p>",
    expectedItems: ["item1-old", "item2-old"],
  },
  {
    name: "selector targets multiple items",
    target: ".item",
    expectedOwner: "owner-old",
    expectedPanel: "panel-old",
    expectedItems: ["<p>new</p>", "<p>new</p>"],
  },
  {
    name: "missing selector updates nothing",
    target: "#missing",
    expectedOwner: "owner-old",
    expectedPanel: "panel-old",
    expectedItems: ["item1-old", "item2-old"],
  },
];

test.each(streamTargetCases)(
  "bridge-stream resolves target: $name",
  ({ target, expectedOwner, expectedPanel, expectedItems }) => {
    const doc = setup();

    const owner = doc.createElement("div");
    owner.setAttribute("id", "owner");
    owner.innerHTML = "owner-old";
    doc.body.appendChild(owner);

    const panel = doc.createElement("div");
    panel.setAttribute("id", "panel");
    panel.innerHTML = "panel-old";
    doc.body.appendChild(panel);

    const items: MockElement[] = [];
    for (const id of ["item1", "item2"]) {
      const item = doc.createElement("span");
      item.setAttribute("id", id);
      item.setAttribute("class", "item");
      item.innerHTML = `${id}-old`;
      doc.body.appendChild(item);
      items.push(item);
    }

    owner.setAttribute("data-insular-bridge-stream", "/events");
    mountBridgeStreams(doc as unknown as ParentNode);

    const message: Record<string, unknown> = { html: "<p>new</p>" };
    if (target !== undefined) {
      message.target = target;
    }

    MockEventSource.instances[0].dispatchMessage(JSON.stringify(message));

    assertEquals(owner.innerHTML, expectedOwner);
    assertEquals(panel.innerHTML, expectedPanel);
    assertEquals(
      items.map((item) => item.innerHTML),
      expectedItems,
    );
  },
);

test.each([
  { name: "bang selector", selector: "!!!" },
  { name: "unclosed bracket", selector: "[" },
  { name: "unclosed attribute", selector: "a[" },
  { name: "invalid pseudo", selector: ":has(" },
])(
  "bridge-stream ignores invalid CSS selector target: $name",
  ({ selector }) => {
    const doc = setup();

    const owner = doc.createElement("div");
    owner.setAttribute("id", "owner");
    owner.innerHTML = "owner-old";
    owner.setAttribute("data-insular-bridge-stream", "/events");
    doc.body.appendChild(owner);

    const panel = doc.createElement("div");
    panel.setAttribute("id", "panel");
    panel.innerHTML = "panel-old";
    doc.body.appendChild(panel);

    const originalQuery = doc.querySelectorAll.bind(doc);
    const invalidSelectors = new Set(["!!!", "[", "a[", ":has("]);
    doc.querySelectorAll = (query: string) => {
      if (invalidSelectors.has(query)) {
        throw new SyntaxError(`invalid selector: ${query}`);
      }
      return originalQuery(query);
    };

    let renderCount = 0;
    owner.addEventListener("insular:render", () => {
      renderCount += 1;
    });

    mountBridgeStreams(doc as unknown as ParentNode);

    const { errors } = captureConsoleError(() => {
      MockEventSource.instances[0].dispatchMessage(
        JSON.stringify({ target: selector, html: "<p>new</p>" }),
      );
    });

    assertEquals(owner.innerHTML, "owner-old");
    assertEquals(panel.innerHTML, "panel-old");
    assertEquals(renderCount, 0);
    assertEquals(errors.length, 1);
    assert(
      errors[0].includes("stream") &&
        errors[0].includes("invalid target selector") &&
        errors[0].includes(selector),
      `expected stream invalid selector error for ${selector}, got ${errors[0]}`,
    );
  },
);

test("bridge-stream document target updates document.body", () => {
  const doc = setup();
  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  el.innerHTML = "old";
  doc.body.appendChild(el);

  mountBridgeStreams(doc as unknown as ParentNode);
  MockEventSource.instances[0].dispatchMessage(
    JSON.stringify({ target: "document", html: "<p>new</p>" }),
  );

  assertEquals(doc.body.innerHTML, "<p>new</p>");
});

test.each([
  {
    name: "owner",
    target: undefined,
    expectedTargetIds: ["owner"],
  },
  {
    name: "selector",
    target: "#panel",
    expectedTargetIds: ["panel"],
  },
  {
    name: "multiple targets",
    target: ".item",
    expectedTargetIds: ["item1", "item2"],
  },
])(
  "bridge-stream dispatches insular:render for $name",
  ({ target, expectedTargetIds }) => {
    const doc = setup();

    const owner = doc.createElement("div");
    owner.setAttribute("id", "owner");
    doc.body.appendChild(owner);

    const panel = doc.createElement("div");
    panel.setAttribute("id", "panel");
    doc.body.appendChild(panel);

    for (const id of ["item1", "item2"]) {
      const item = doc.createElement("span");
      item.setAttribute("id", id);
      item.setAttribute("class", "item");
      doc.body.appendChild(item);
    }

    const rendered: Array<{ id: string; bubbles: boolean }> = [];
    doc.body.addEventListener("insular:render", (event) => {
      const targetEl = event.target as unknown as MockElement;
      rendered.push({
        id: targetEl.getAttribute("id") ?? "",
        bubbles: event.bubbles,
      });
    });

    owner.setAttribute("data-insular-bridge-stream", "/events");
    mountBridgeStreams(doc as unknown as ParentNode);

    const message: Record<string, unknown> = { html: "<p>new</p>" };
    if (target !== undefined) {
      message.target = target;
    }

    MockEventSource.instances[0].dispatchMessage(JSON.stringify(message));

    assertEquals(
      rendered,
      expectedTargetIds.map((id) => ({ id, bubbles: true })),
    );
  },
);

test.each([
  { name: "malformed JSON", raw: "{" },
  { name: "empty string", raw: "" },
  { name: "null JSON", raw: "null" },
  { name: "array JSON", raw: "[]" },
  { name: "wrong html type", raw: JSON.stringify({ html: 5 }) },
  { name: "wrong target type", raw: JSON.stringify({ target: 1 }) },
  { name: "undefined data", raw: undefined },
])("bridge-stream reports malformed message: $name", ({ raw }) => {
  const doc = setup();
  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  el.innerHTML = "<span>old</span>";
  doc.body.appendChild(el);

  let renderCount = 0;
  el.addEventListener("insular:render", () => {
    renderCount += 1;
  });

  mountBridgeStreams(doc as unknown as ParentNode);

  const { errors } = captureConsoleError(() => {
    MockEventSource.instances[0].dispatchMessage(raw);
  });

  assertEquals(el.innerHTML, "<span>old</span>");
  assertEquals(renderCount, 0);
  assertEquals(errors.length, 1);
  assert(
    errors[0].includes("stream:"),
    `expected stream message error, got ${errors[0]}`,
  );
});
