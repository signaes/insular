/**
 * Tests for the salt bridge HTTP-request sublayer and bridge actions.
 *
 * @module
 */

import {
  assert,
  assertEquals,
  assertSame,
} from "../../runtime/tests/assert.ts";
import {
  MockCustomEvent,
  MockDocument,
  MockElement,
  MockEvent,
} from "../../runtime/tests/dom-mock.ts";
import { bridgeRequest } from "../src/bridge.ts";
import { getComponent } from "../src/actions/get-component.ts";
import { get } from "../src/actions/get.ts";
import { postComponent } from "../src/actions/post-component.ts";
import { post } from "../src/actions/post.ts";
import { putComponent } from "../src/actions/put-component.ts";
import { parseRequestOptions, request } from "../src/actions/request.ts";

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
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Event = MockEvent;
  (globalThis as unknown as Record<string, unknown>).CustomEvent =
    MockCustomEvent;
  (globalThis as unknown as Record<string, unknown>).Element = MockElement;
  (globalThis as unknown as Record<string, unknown>).FormData = MockFormData;
  (globalThis as unknown as Record<string, unknown>).HTMLFormElement =
    MockHTMLFormElement;
  return doc;
}

type FetchCall = {
  url: string;
  init: RequestInit;
  headers: Record<string, string>;
};

function mockFetch(
  response: {
    ok: boolean;
    text?: string;
    status?: number;
    textRejects?: string;
  } = { ok: true, text: "" },
  onFetch?: (url: string, init: RequestInit) => void,
): FetchCall[] {
  const calls: FetchCall[] = [];

  (globalThis as unknown as Record<string, unknown>).fetch = (
    url: string,
    init: RequestInit,
  ) => {
    const headers = (init.headers as Record<string, string> | undefined) ?? {};
    calls.push({ url, init, headers });
    onFetch?.(url, init);

    if (!response.ok) {
      return Promise.resolve({
        ok: false,
        status: response.status ?? 500,
        text: () => Promise.resolve(response.text ?? ""),
      });
    }

    if (response.textRejects !== undefined) {
      return Promise.resolve({
        ok: true,
        text: () => Promise.reject(new Error(response.textRejects)),
      });
    }

    return Promise.resolve({
      ok: true,
      text: () => Promise.resolve(response.text ?? ""),
    });
  };

  return calls;
}

function mockFetchError(message: string): void {
  (globalThis as unknown as Record<string, unknown>).fetch = () => {
    return Promise.reject(new Error(message));
  };
}

function clickEvent(target: MockElement): Event {
  const event = new MockEvent("click", { bubbles: true });
  event.currentTarget = target as unknown as EventTarget;
  return event as unknown as Event;
}

function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

function sortedRecord(
  record: Record<string, string | undefined>,
): Record<string, string | undefined> {
  const entries = Object.entries(record)
    .filter(([, value]) => value !== undefined)
    .sort(([left], [right]) => left.localeCompare(right));

  return Object.fromEntries(entries);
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

type BridgeSuccessCase = {
  name: string;
  method: string;
  url: string;
  body?: BodyInit;
  headers?: Record<string, string>;
  expectedHeaders: Record<string, string>;
  expectedBody: unknown;
};

const bridgeSuccessCases: BridgeSuccessCase[] = [
  {
    name: "GET with default headers and body",
    method: "GET",
    url: "/panel.html",
    expectedHeaders: { "X-Insular-Bridge": "1" },
    expectedBody: undefined,
  },
  {
    name: "custom headers are merged",
    method: "GET",
    url: "/panel.html",
    headers: { "X-Custom": "yes" },
    expectedHeaders: { "X-Insular-Bridge": "1", "X-Custom": "yes" },
    expectedBody: undefined,
  },
  {
    name: "custom headers can override the bridge header",
    method: "GET",
    url: "/panel.html",
    headers: { "X-Insular-Bridge": "override" },
    expectedHeaders: { "X-Insular-Bridge": "override" },
    expectedBody: undefined,
  },
  {
    name: "POST forwards method url and body",
    method: "POST",
    url: "/api",
    body: "a=1",
    headers: { "Content-Type": "text/plain" },
    expectedHeaders: {
      "X-Insular-Bridge": "1",
      "Content-Type": "text/plain",
    },
    expectedBody: "a=1",
  },
];

test.each(bridgeSuccessCases)(
  "bridgeRequest succeeds: $name",
  async (testCase) => {
    const doc = setup();
    const calls = mockFetch({ ok: true, text: "<p>loaded</p>" });

    const panel = doc.createElement("div");
    panel.setAttribute("class", "panel");
    doc.body.appendChild(panel);

    let renderTarget: EventTarget | null = null;
    let renderBubbles: boolean | undefined;
    panel.addEventListener("insular:render", (event) => {
      renderTarget = event.target;
      renderBubbles = event.bubbles;
    });

    const button = doc.createElement("button");
    const event = clickEvent(button);

    await bridgeRequest({
      method: testCase.method,
      url: testCase.url,
      target: ".panel",
      body: testCase.body,
      headers: testCase.headers,
      event,
    });

    assertEquals(calls.length, 1);
    assertEquals(calls[0].url, testCase.url);
    assertEquals(calls[0].init.method, testCase.method);
    assertEquals(calls[0].init.body, testCase.expectedBody);
    assertEquals(
      sortedRecord(calls[0].headers),
      sortedRecord(testCase.expectedHeaders),
    );
    assertEquals(panel.innerHTML, "<p>loaded</p>");
    assertSame(renderTarget, panel as unknown as EventTarget);
    assertEquals(renderBubbles, true);
    assertEquals(panel.hasAttribute("data-insular-bridge-requesting"), false);
  },
);

test.each([
  {
    name: "innerHTML default",
    swap: undefined,
    expected: "<p>new</p>",
    replaceTarget: false,
  },
  {
    name: "innerHTML explicit",
    swap: "innerHTML",
    expected: "<p>new</p>",
    replaceTarget: false,
  },
  {
    name: "append",
    swap: "append",
    expected: "<span>old</span><p>new</p>",
    replaceTarget: false,
  },
  {
    name: "prepend",
    swap: "prepend",
    expected: "<p>new</p><span>old</span>",
    replaceTarget: false,
  },
  {
    name: "none",
    swap: "none",
    expected: "<span>old</span>",
    replaceTarget: false,
  },
  {
    name: "unknown swap falls back to innerHTML",
    swap: "bogus",
    expected: "<p>new</p>",
    replaceTarget: false,
  },
  {
    name: "outerHTML",
    swap: "outerHTML",
    expected: "<p>new</p>",
    replaceTarget: true,
  },
])("bridgeRequest supports swap mode: $name", async (testCase) => {
  const doc = setup();
  mockFetch({ ok: true, text: "<p>new</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  panel.innerHTML = "<span>old</span>";
  doc.body.appendChild(panel);

  const button = doc.createElement("button");
  await bridgeRequest({
    method: "GET",
    url: "/panel",
    target: ".panel",
    swap: testCase.swap,
    event: clickEvent(button),
  });

  if (testCase.replaceTarget) {
    assertEquals(doc.body.innerHTML, testCase.expected);
    return;
  }

  assertEquals(panel.innerHTML, testCase.expected);
});

test.each([
  { name: "omitted target", target: undefined, expected: "button" },
  { name: "self target", target: "self", expected: "button" },
  { name: "document target", target: "document", expected: "body" },
])("bridgeRequest resolves $name", async ({ target, expected }) => {
  const doc = setup();
  mockFetch({ ok: true, text: "<p>new</p>" });

  const button = doc.createElement("button");
  const event = clickEvent(button);

  await bridgeRequest({
    method: "GET",
    url: "/panel",
    target,
    event,
  });

  if (expected === "body") {
    assertEquals(doc.body.innerHTML, "<p>new</p>");
    return;
  }

  assertEquals(button.innerHTML, "<p>new</p>");
});

test("bridgeRequest marks every target requesting during the fetch", async () => {
  const doc = setup();
  const targets: MockElement[] = [];

  for (const id of ["a", "b"]) {
    const el = doc.createElement("div");
    el.setAttribute("id", id);
    el.setAttribute("class", "item");
    doc.body.appendChild(el);
    targets.push(el);
  }

  const during: Array<{ id: string; requesting: boolean }> = [];
  mockFetch({ ok: true, text: "<p>x</p>" }, () => {
    for (const el of targets) {
      during.push({
        id: el.getAttribute("id") ?? "",
        requesting: el.hasAttribute("data-insular-bridge-requesting"),
      });
    }
  });

  const renderCounts = [0, 0];
  targets[0].addEventListener("insular:render", () => {
    renderCounts[0] += 1;
  });
  targets[1].addEventListener("insular:render", () => {
    renderCounts[1] += 1;
  });

  const button = doc.createElement("button");
  await bridgeRequest({
    method: "GET",
    url: "/items",
    target: ".item",
    event: clickEvent(button),
  });

  assertEquals(during, [
    { id: "a", requesting: true },
    { id: "b", requesting: true },
  ]);
  assertEquals(renderCounts, [1, 1]);

  for (const el of targets) {
    assertEquals(el.innerHTML, "<p>x</p>");
    assertEquals(el.hasAttribute("data-insular-bridge-requesting"), false);
  }
});

test("bridgeRequest with unmatched target still fetches without swapping", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>x</p>" });
  const button = doc.createElement("button");

  await bridgeRequest({
    method: "GET",
    url: "/panel",
    target: ".missing",
    event: clickEvent(button),
  });

  assertEquals(calls.length, 1);
  assertEquals(button.innerHTML, "");
});

type BridgeErrorCase = {
  name: string;
  installFetch: () => void;
  errorIncludes: string;
};

const bridgeErrorCases: BridgeErrorCase[] = [
  {
    name: "HTTP 404",
    installFetch: () => mockFetch({ ok: false, status: 404, text: "missing" }),
    errorIncludes: "HTTP 404",
  },
  {
    name: "HTTP default status",
    installFetch: () => mockFetch({ ok: false }),
    errorIncludes: "HTTP 500",
  },
  {
    name: "network rejection",
    installFetch: () => mockFetchError("network error"),
    errorIncludes: "network error",
  },
  {
    name: "response body rejection",
    installFetch: () => mockFetch({ ok: true, textRejects: "body failed" }),
    errorIncludes: "body failed",
  },
];

test.each(bridgeErrorCases)(
  "bridgeRequest dispatches bridge-error on $name",
  async ({ installFetch, errorIncludes }) => {
    const doc = setup();
    installFetch();

    const panel = doc.createElement("div");
    panel.setAttribute("class", "panel");
    doc.body.appendChild(panel);

    let detail: unknown = null;
    let bubbles: boolean | undefined;
    let renderCount = 0;

    panel.addEventListener("insular:bridge-error", (event) => {
      detail = (event as unknown as MockCustomEvent).detail;
      bubbles = event.bubbles;
    });
    panel.addEventListener("insular:render", () => {
      renderCount += 1;
    });

    const button = doc.createElement("button");
    await bridgeRequest({
      method: "GET",
      url: "/panel.html",
      target: ".panel",
      event: clickEvent(button),
    });

    assertEquals(renderCount, 0);
    assertEquals(panel.hasAttribute("data-insular-bridge-requesting"), false);
    assertEquals(bubbles, true);

    const record = detail as { url?: unknown; error?: unknown };
    assertEquals(record.url, "/panel.html");
    const errorText = String(record.error);
    assert(typeof record.error === "string");
    assert(
      errorText.includes(errorIncludes),
      `expected ${errorIncludes} in ${errorText}`,
    );
  },
);

test("bridgeRequest reports bridge-error when fetch is missing", async () => {
  const doc = setup();
  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);

  let detail: unknown = null;
  panel.addEventListener("insular:bridge-error", (event) => {
    detail = (event as unknown as MockCustomEvent).detail;
  });

  const globals = globalThis as unknown as Record<string, unknown>;
  const originalFetch = globals.fetch;
  globals.fetch = undefined;

  try {
    const button = doc.createElement("button");
    await bridgeRequest({
      method: "GET",
      url: "/panel",
      target: ".panel",
      event: clickEvent(button),
    });
  } finally {
    globals.fetch = originalFetch;
  }

  const record = detail as { url?: unknown; error?: unknown };
  assertEquals(record.url, "/panel");
  const errorText = String(record.error);
  assert(typeof record.error === "string");
  assert(errorText.includes("fetch"), `expected fetch error in ${errorText}`);
  assertEquals(panel.hasAttribute("data-insular-bridge-requesting"), false);
});

type BridgeActionCase = {
  name: string;
  action: (event: Event, args: unknown[]) => void;
  trigger: "form" | "button";
  args: unknown[];
  expectedMethod: string;
  expectedComponent: boolean;
  expectBody: boolean;
  expectedPanel: string;
};

const bridgeActionCases: BridgeActionCase[] = [
  {
    name: "get on button",
    action: get,
    trigger: "button",
    args: ["/api", ".panel"],
    expectedMethod: "GET",
    expectedComponent: false,
    expectBody: false,
    expectedPanel: "<p>ok</p>",
  },
  {
    name: "get on form ignores form data and forwards swap",
    action: get,
    trigger: "form",
    args: ["/api", ".panel", "append"],
    expectedMethod: "GET",
    expectedComponent: false,
    expectBody: false,
    expectedPanel: "<span>old</span><p>ok</p>",
  },
  {
    name: "getComponent on button",
    action: getComponent,
    trigger: "button",
    args: ["/api", ".panel"],
    expectedMethod: "GET",
    expectedComponent: true,
    expectBody: false,
    expectedPanel: "<p>ok</p>",
  },
  {
    name: "getComponent on form ignores form data",
    action: getComponent,
    trigger: "form",
    args: ["/api", ".panel"],
    expectedMethod: "GET",
    expectedComponent: true,
    expectBody: false,
    expectedPanel: "<p>ok</p>",
  },
  {
    name: "post on button has no body",
    action: post,
    trigger: "button",
    args: ["/api", ".panel"],
    expectedMethod: "POST",
    expectedComponent: false,
    expectBody: false,
    expectedPanel: "<p>ok</p>",
  },
  {
    name: "post on form sends FormData",
    action: post,
    trigger: "form",
    args: ["/api", ".panel"],
    expectedMethod: "POST",
    expectedComponent: false,
    expectBody: true,
    expectedPanel: "<p>ok</p>",
  },
  {
    name: "postComponent on button has no body",
    action: postComponent,
    trigger: "button",
    args: ["/api", ".panel"],
    expectedMethod: "POST",
    expectedComponent: true,
    expectBody: false,
    expectedPanel: "<p>ok</p>",
  },
  {
    name: "postComponent on form sends FormData",
    action: postComponent,
    trigger: "form",
    args: ["/api", ".panel"],
    expectedMethod: "POST",
    expectedComponent: true,
    expectBody: true,
    expectedPanel: "<p>ok</p>",
  },
  {
    name: "putComponent on button has no body",
    action: putComponent,
    trigger: "button",
    args: ["/api", ".panel"],
    expectedMethod: "PUT",
    expectedComponent: true,
    expectBody: false,
    expectedPanel: "<p>ok</p>",
  },
  {
    name: "putComponent on form sends FormData",
    action: putComponent,
    trigger: "form",
    args: ["/api", ".panel"],
    expectedMethod: "PUT",
    expectedComponent: true,
    expectBody: true,
    expectedPanel: "<p>ok</p>",
  },
];

test.each(bridgeActionCases)("bridge action: $name", async (testCase) => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  panel.innerHTML = "<span>old</span>";
  doc.body.appendChild(panel);

  const trigger =
    testCase.trigger === "form"
      ? new MockHTMLFormElement()
      : doc.createElement("button");
  doc.body.appendChild(trigger);

  testCase.action(clickEvent(trigger), testCase.args);
  await flush();

  assertEquals(calls.length, 1);
  assertEquals(calls[0].url, "/api");
  assertEquals(calls[0].init.method, testCase.expectedMethod);
  assertEquals(calls[0].headers["X-Insular-Bridge"], "1");
  assertEquals(
    calls[0].headers["X-Insular-Component"],
    testCase.expectedComponent ? "true" : undefined,
  );
  assertEquals(calls[0].init.body instanceof MockFormData, testCase.expectBody);
  assertEquals(panel.innerHTML, testCase.expectedPanel);
});

test.each([
  { name: "get", action: get, expectedMethod: "GET" },
  { name: "post", action: post, expectedMethod: "POST" },
  {
    name: "getComponent",
    action: getComponent,
    expectedMethod: "GET",
  },
  {
    name: "postComponent",
    action: postComponent,
    expectedMethod: "POST",
  },
  {
    name: "putComponent",
    action: putComponent,
    expectedMethod: "PUT",
  },
])(
  "$name action defaults target to event current target",
  async ({ action, expectedMethod }) => {
    const doc = setup();
    const calls = mockFetch({ ok: true, text: "<p>ok</p>" });
    const button = doc.createElement("button");
    doc.body.appendChild(button);

    action(clickEvent(button), ["/api"]);
    await flush();

    assertEquals(calls.length, 1);
    assertEquals(calls[0].init.method, expectedMethod);
    assertEquals(button.innerHTML, "<p>ok</p>");
  },
);

type RequestOptionsCase = {
  name: string;
  raw: string;
  ok: boolean;
  value?: Record<string, unknown>;
  errorEquals?: string;
};

const requestOptionsCases: RequestOptionsCase[] = [
  {
    name: "minimal options",
    raw: JSON.stringify({ method: "GET", url: "/x" }),
    ok: true,
    value: { method: "GET", url: "/x" },
  },
  {
    name: "full options",
    raw: JSON.stringify({
      method: "POST",
      url: "/x",
      target: ".panel",
      swap: "append",
      body: { a: 1 },
      headers: { "X-Test": "1" },
    }),
    ok: true,
    value: {
      method: "POST",
      url: "/x",
      target: ".panel",
      swap: "append",
      body: { a: 1 },
      headers: { "X-Test": "1" },
    },
  },
  {
    name: "empty headers object",
    raw: JSON.stringify({ method: "GET", url: "/x", headers: {} }),
    ok: true,
    value: { method: "GET", url: "/x", headers: {} },
  },
  {
    name: "body string",
    raw: JSON.stringify({ method: "POST", url: "/x", body: "raw" }),
    ok: true,
    value: { method: "POST", url: "/x", body: "raw" },
  },
  {
    name: "body number",
    raw: JSON.stringify({ method: "POST", url: "/x", body: 42 }),
    ok: true,
    value: { method: "POST", url: "/x", body: 42 },
  },
  {
    name: "body boolean",
    raw: JSON.stringify({ method: "POST", url: "/x", body: false }),
    ok: true,
    value: { method: "POST", url: "/x", body: false },
  },
  {
    name: "body array",
    raw: JSON.stringify({ method: "POST", url: "/x", body: [1, 2] }),
    ok: true,
    value: { method: "POST", url: "/x", body: [1, 2] },
  },
  {
    name: "body null",
    raw: JSON.stringify({ method: "POST", url: "/x", body: null }),
    ok: true,
    value: { method: "POST", url: "/x", body: null },
  },
  {
    name: "target array",
    raw: JSON.stringify({
      method: "GET",
      url: "/x",
      target: [".a", ".b"],
    }),
    ok: true,
    value: { method: "GET", url: "/x", target: [".a", ".b"] },
  },
  {
    name: "extra fields are ignored",
    raw: JSON.stringify({
      method: "GET",
      url: "/x",
      extra: "ignored",
    }),
    ok: true,
    value: { method: "GET", url: "/x" },
  },
  {
    name: "empty strings are accepted",
    raw: JSON.stringify({ method: "", url: "" }),
    ok: true,
    value: { method: "", url: "" },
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
    name: "string JSON",
    raw: '"x"',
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
    name: "missing method",
    raw: JSON.stringify({ url: "/x" }),
    ok: false,
    errorEquals: "invalid method",
  },
  {
    name: "missing url",
    raw: JSON.stringify({ method: "GET" }),
    ok: false,
    errorEquals: "invalid url",
  },
  {
    name: "missing method and url",
    raw: "{}",
    ok: false,
    errorEquals: "invalid method; invalid url",
  },
  {
    name: "method number",
    raw: JSON.stringify({ method: 1, url: "/x" }),
    ok: false,
    errorEquals: "invalid method",
  },
  {
    name: "method null",
    raw: JSON.stringify({ method: null, url: "/x" }),
    ok: false,
    errorEquals: "invalid method",
  },
  {
    name: "method array",
    raw: JSON.stringify({ method: [], url: "/x" }),
    ok: false,
    errorEquals: "invalid method",
  },
  {
    name: "method object",
    raw: JSON.stringify({ method: {}, url: "/x" }),
    ok: false,
    errorEquals: "invalid method",
  },
  {
    name: "method boolean",
    raw: JSON.stringify({ method: true, url: "/x" }),
    ok: false,
    errorEquals: "invalid method",
  },
  {
    name: "url number",
    raw: JSON.stringify({ method: "GET", url: 2 }),
    ok: false,
    errorEquals: "invalid url",
  },
  {
    name: "url null",
    raw: JSON.stringify({ method: "GET", url: null }),
    ok: false,
    errorEquals: "invalid url",
  },
  {
    name: "url array",
    raw: JSON.stringify({ method: "GET", url: [] }),
    ok: false,
    errorEquals: "invalid url",
  },
  {
    name: "url object",
    raw: JSON.stringify({ method: "GET", url: {} }),
    ok: false,
    errorEquals: "invalid url",
  },
  {
    name: "url boolean",
    raw: JSON.stringify({ method: "GET", url: false }),
    ok: false,
    errorEquals: "invalid url",
  },
  {
    name: "swap number",
    raw: JSON.stringify({ method: "GET", url: "/x", swap: 3 }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "swap null",
    raw: JSON.stringify({ method: "GET", url: "/x", swap: null }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "swap array",
    raw: JSON.stringify({ method: "GET", url: "/x", swap: [] }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "swap object",
    raw: JSON.stringify({ method: "GET", url: "/x", swap: {} }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "swap boolean",
    raw: JSON.stringify({ method: "GET", url: "/x", swap: false }),
    ok: false,
    errorEquals: "invalid swap",
  },
  {
    name: "headers array",
    raw: JSON.stringify({ method: "GET", url: "/x", headers: [] }),
    ok: false,
    errorEquals: "bad headers",
  },
  {
    name: "headers null",
    raw: JSON.stringify({ method: "GET", url: "/x", headers: null }),
    ok: false,
    errorEquals: "bad headers",
  },
  {
    name: "headers string",
    raw: JSON.stringify({ method: "GET", url: "/x", headers: "x" }),
    ok: false,
    errorEquals: "bad headers",
  },
  {
    name: "headers number",
    raw: JSON.stringify({ method: "GET", url: "/x", headers: 1 }),
    ok: false,
    errorEquals: "bad headers",
  },
  {
    name: "headers boolean",
    raw: JSON.stringify({ method: "GET", url: "/x", headers: true }),
    ok: false,
    errorEquals: "bad headers",
  },
  {
    name: "header value number",
    raw: JSON.stringify({
      method: "GET",
      url: "/x",
      headers: { "X-Test": 1 },
    }),
    ok: false,
    errorEquals: "bad header X-Test",
  },
  {
    name: "header value null",
    raw: JSON.stringify({
      method: "GET",
      url: "/x",
      headers: { "X-Test": null },
    }),
    ok: false,
    errorEquals: "bad header X-Test",
  },
  {
    name: "header value array",
    raw: JSON.stringify({
      method: "GET",
      url: "/x",
      headers: { "X-Test": [] },
    }),
    ok: false,
    errorEquals: "bad header X-Test",
  },
  {
    name: "header value object",
    raw: JSON.stringify({
      method: "GET",
      url: "/x",
      headers: { "X-Test": {} },
    }),
    ok: false,
    errorEquals: "bad header X-Test",
  },
  {
    name: "header value boolean",
    raw: JSON.stringify({
      method: "GET",
      url: "/x",
      headers: { "X-Test": true },
    }),
    ok: false,
    errorEquals: "bad header X-Test",
  },
  {
    name: "multiple bad headers are reported in order",
    raw: JSON.stringify({
      method: "GET",
      url: "/x",
      headers: { "X-One": 1, "X-Two": 2 },
    }),
    ok: false,
    errorEquals: "bad header X-One; bad header X-Two",
  },
  {
    name: "missing method and bad headers shape",
    raw: JSON.stringify({ url: "/x", headers: [] }),
    ok: false,
    errorEquals: "invalid method; bad headers",
  },
  {
    name: "missing method and url with bad header value",
    raw: JSON.stringify({ headers: { "X-Test": 1 } }),
    ok: false,
    errorEquals: "invalid method; invalid url; bad header X-Test",
  },
  {
    name: "wrong swap and bad headers shape",
    raw: JSON.stringify({
      method: "GET",
      url: "/x",
      swap: 1,
      headers: null,
    }),
    ok: false,
    errorEquals: "invalid swap; bad headers",
  },
  {
    name: "all field and header errors are reported in order",
    raw: JSON.stringify({
      method: 1,
      url: [],
      swap: false,
      headers: { "X-One": 1, "X-Two": null },
    }),
    ok: false,
    errorEquals:
      "invalid method; invalid url; invalid swap; bad header X-One; bad header X-Two",
  },
];

test.each(requestOptionsCases)(
  "parseRequestOptions handles $name",
  (testCase) => {
    const result = parseRequestOptions(testCase.raw);

    assertEquals(result.ok, testCase.ok, testCase.name);

    if (result.ok) {
      assertEquals<unknown>(result.value, testCase.value, testCase.name);
      return;
    }

    assert(result.error.length > 0, testCase.name);

    if (testCase.errorEquals !== undefined) {
      assertEquals(result.error, testCase.errorEquals, testCase.name);
    }
  },
);

test.each([
  { name: "number", raw: 42 },
  { name: "null", raw: null },
  { name: "undefined", raw: undefined },
  { name: "object", raw: {} },
  { name: "array", raw: [] },
  { name: "boolean", raw: true },
])("request action rejects non-string argument: $name", async ({ raw }) => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>ok</p>" });
  const button = doc.createElement("button");
  const event = clickEvent(button);

  const { errors } = captureConsoleError(() => {
    request(event, [raw]);
  });
  await flush();

  assertEquals(calls.length, 0);
  assertEquals(errors.length, 1);
  assert(
    errors[0].includes("expects a JSON string"),
    `expected type error, got ${errors[0]}`,
  );
});

test.each([
  { name: "malformed JSON", raw: "{", errorIncludes: "insular: request:" },
  {
    name: "null JSON",
    raw: "null",
    errorIncludes: "not an object",
  },
  {
    name: "missing url",
    raw: JSON.stringify({ method: "GET" }),
    errorIncludes: "invalid url",
  },
  {
    name: "missing method",
    raw: JSON.stringify({ url: "/x" }),
    errorIncludes: "invalid method",
  },
  {
    name: "wrong swap type",
    raw: JSON.stringify({ method: "GET", url: "/x", swap: 1 }),
    errorIncludes: "invalid swap",
  },
  {
    name: "bad headers shape",
    raw: JSON.stringify({ method: "GET", url: "/x", headers: [] }),
    errorIncludes: "bad headers",
  },
  {
    name: "bad header value",
    raw: JSON.stringify({
      method: "GET",
      url: "/x",
      headers: { "X-Test": 1 },
    }),
    errorIncludes: "bad header X-Test",
  },
  {
    name: "combined field and header errors",
    raw: JSON.stringify({ method: 1, headers: { "X-Test": 1 } }),
    errorIncludes: "invalid method; invalid url; bad header X-Test",
  },
])(
  "request action reports invalid options: $name",
  async ({ raw, errorIncludes }) => {
    const doc = setup();
    const calls = mockFetch({ ok: true, text: "<p>ok</p>" });
    const button = doc.createElement("button");
    const event = clickEvent(button);

    const { errors } = captureConsoleError(() => {
      request(event, [raw]);
    });
    await flush();

    assertEquals(calls.length, 0);
    assertEquals(errors.length, 1);
    assert(
      errors[0].includes(errorIncludes),
      `expected ${errorIncludes} in ${errors[0]}`,
    );
  },
);

type RequestEncodeCase = {
  name: string;
  options: Record<string, unknown>;
  targetKind: "panel" | "button";
  expectedMethod: string;
  expectedUrl: string;
  expectedBody: unknown;
  expectedHeaders: Record<string, string>;
  expectedTargetHtml: string;
};

const requestEncodeCases: RequestEncodeCase[] = [
  {
    name: "minimal GET to selector target",
    options: { method: "GET", url: "/x", target: ".panel" },
    targetKind: "panel",
    expectedMethod: "GET",
    expectedUrl: "/x",
    expectedBody: undefined,
    expectedHeaders: { "X-Insular-Bridge": "1" },
    expectedTargetHtml: "<p>ok</p>",
  },
  {
    name: "swap append is forwarded",
    options: {
      method: "GET",
      url: "/x",
      target: ".panel",
      swap: "append",
    },
    targetKind: "panel",
    expectedMethod: "GET",
    expectedUrl: "/x",
    expectedBody: undefined,
    expectedHeaders: { "X-Insular-Bridge": "1" },
    expectedTargetHtml: "<span>old</span><p>ok</p>",
  },
  {
    name: "headers are forwarded",
    options: {
      method: "GET",
      url: "/x",
      target: ".panel",
      headers: { "X-Test": "1" },
    },
    targetKind: "panel",
    expectedMethod: "GET",
    expectedUrl: "/x",
    expectedBody: undefined,
    expectedHeaders: { "X-Insular-Bridge": "1", "X-Test": "1" },
    expectedTargetHtml: "<p>ok</p>",
  },
  {
    name: "string body is sent as is",
    options: {
      method: "POST",
      url: "/x",
      target: ".panel",
      body: "raw",
    },
    targetKind: "panel",
    expectedMethod: "POST",
    expectedUrl: "/x",
    expectedBody: "raw",
    expectedHeaders: { "X-Insular-Bridge": "1" },
    expectedTargetHtml: "<p>ok</p>",
  },
  {
    name: "object body is JSON encoded",
    options: {
      method: "POST",
      url: "/x",
      target: ".panel",
      body: { a: 1 },
    },
    targetKind: "panel",
    expectedMethod: "POST",
    expectedUrl: "/x",
    expectedBody: '{"a":1}',
    expectedHeaders: {
      "X-Insular-Bridge": "1",
      "Content-Type": "application/json",
    },
    expectedTargetHtml: "<p>ok</p>",
  },
  {
    name: "array body is JSON encoded",
    options: {
      method: "POST",
      url: "/x",
      target: ".panel",
      body: [1, 2],
    },
    targetKind: "panel",
    expectedMethod: "POST",
    expectedUrl: "/x",
    expectedBody: "[1,2]",
    expectedHeaders: {
      "X-Insular-Bridge": "1",
      "Content-Type": "application/json",
    },
    expectedTargetHtml: "<p>ok</p>",
  },
  {
    name: "number body is JSON encoded",
    options: {
      method: "POST",
      url: "/x",
      target: ".panel",
      body: 42,
    },
    targetKind: "panel",
    expectedMethod: "POST",
    expectedUrl: "/x",
    expectedBody: "42",
    expectedHeaders: {
      "X-Insular-Bridge": "1",
      "Content-Type": "application/json",
    },
    expectedTargetHtml: "<p>ok</p>",
  },
  {
    name: "boolean body is JSON encoded",
    options: {
      method: "POST",
      url: "/x",
      target: ".panel",
      body: true,
    },
    targetKind: "panel",
    expectedMethod: "POST",
    expectedUrl: "/x",
    expectedBody: "true",
    expectedHeaders: {
      "X-Insular-Bridge": "1",
      "Content-Type": "application/json",
    },
    expectedTargetHtml: "<p>ok</p>",
  },
  {
    name: "null body sends no body and no content type",
    options: {
      method: "POST",
      url: "/x",
      target: ".panel",
      body: null,
    },
    targetKind: "panel",
    expectedMethod: "POST",
    expectedUrl: "/x",
    expectedBody: undefined,
    expectedHeaders: { "X-Insular-Bridge": "1" },
    expectedTargetHtml: "<p>ok</p>",
  },
  {
    name: "custom content type wins over the JSON default",
    options: {
      method: "POST",
      url: "/x",
      target: ".panel",
      body: { a: 1 },
      headers: { "Content-Type": "text/plain" },
    },
    targetKind: "panel",
    expectedMethod: "POST",
    expectedUrl: "/x",
    expectedBody: '{"a":1}',
    expectedHeaders: {
      "X-Insular-Bridge": "1",
      "Content-Type": "text/plain",
    },
    expectedTargetHtml: "<p>ok</p>",
  },
  {
    name: "omitted target resolves the event current target",
    options: { method: "GET", url: "/x" },
    targetKind: "button",
    expectedMethod: "GET",
    expectedUrl: "/x",
    expectedBody: undefined,
    expectedHeaders: { "X-Insular-Bridge": "1" },
    expectedTargetHtml: "<p>ok</p>",
  },
  {
    name: "target array is accepted",
    options: { method: "GET", url: "/x", target: [".panel", ".panel"] },
    targetKind: "panel",
    expectedMethod: "GET",
    expectedUrl: "/x",
    expectedBody: undefined,
    expectedHeaders: { "X-Insular-Bridge": "1" },
    expectedTargetHtml: "<p>ok</p>",
  },
];

test.each(requestEncodeCases)(
  "request action sends: $name",
  async (testCase) => {
    const doc = setup();
    const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

    const panel = doc.createElement("div");
    panel.setAttribute("class", "panel");
    panel.innerHTML = "<span>old</span>";
    doc.body.appendChild(panel);

    const button = doc.createElement("button");
    doc.body.appendChild(button);

    const { errors } = captureConsoleError(() => {
      request(clickEvent(button), [JSON.stringify(testCase.options)]);
    });
    await flush();

    assertEquals(errors.length, 0);
    assertEquals(calls.length, 1);
    assertEquals(calls[0].url, testCase.expectedUrl);
    assertEquals(calls[0].init.method, testCase.expectedMethod);
    assertEquals(calls[0].init.body, testCase.expectedBody);
    assertEquals(
      sortedRecord(calls[0].headers),
      sortedRecord(testCase.expectedHeaders),
    );

    if (testCase.targetKind === "panel") {
      assertEquals(panel.innerHTML, testCase.expectedTargetHtml);
      return;
    }

    assertEquals(button.innerHTML, testCase.expectedTargetHtml);
  },
);

test("bridgeRequest reports success and failure", async () => {
  const doc = setup();
  mockFetch({ ok: true, text: "<p>ok</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);

  const button = doc.createElement("button");
  const ok = await bridgeRequest({
    method: "GET",
    url: "/panel",
    target: ".panel",
    event: clickEvent(button),
  });
  assertEquals(ok, true);

  mockFetch({ ok: false, status: 500, text: "" });
  const failed = await bridgeRequest({
    method: "GET",
    url: "/panel",
    target: ".panel",
    event: clickEvent(button),
  });
  assertEquals(failed, false);
});
