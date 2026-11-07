/**
 * Tests for the salt bridge HTTP-request sublayer.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import {
  MockDocument,
  MockElement,
  MockEvent,
  MockCustomEvent,
} from "../../runtime/tests/dom-mock.ts";
import { bridgeRequest } from "../src/bridge.ts";
import { resolveTargets } from "../src/targets.ts";
import { get } from "../src/actions/get.ts";
import { post } from "../src/actions/post.ts";
import { request } from "../src/actions/request.ts";
import { getComponent } from "../src/actions/get-component.ts";
import { postComponent } from "../src/actions/post-component.ts";
import { putComponent } from "../src/actions/put-component.ts";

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
  (globalThis as unknown as Record<string, unknown>).CustomEvent = MockCustomEvent;
  (globalThis as unknown as Record<string, unknown>).FormData = MockFormData;
  (globalThis as unknown as Record<string, unknown>).Element = MockElement;
  (globalThis as unknown as Record<string, unknown>).HTMLFormElement = MockHTMLFormElement;
  return doc;
}

function mockFetch(response: { ok: boolean; text: string; status?: number }) {
  const calls: { url: string; init: RequestInit; headers: Record<string, string> }[] = [];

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

function mockFetchError(message: string) {
  (globalThis as unknown as Record<string, unknown>).fetch = () => {
    return Promise.reject(new Error(message));
  };
}

function clickEvent(target: MockElement): Event {
  const event = new MockEvent("click", { bubbles: true });
  event.currentTarget = target as unknown as EventTarget;
  return event as unknown as Event;
}

test("resolveTargets returns currentTarget for self", () => {
  const doc = setup();
  const button = doc.createElement("button");
  const event = clickEvent(button);

  const targets = resolveTargets("self", event);

  assertEquals(targets.length, 1);
  assertEquals((targets[0] as unknown as MockElement).tagName, "BUTTON");
});

test("resolveTargets returns document.body for document", () => {
  const doc = setup();
  const button = doc.createElement("button");
  const event = clickEvent(button);

  const targets = resolveTargets("document", event);

  assertEquals(targets.length, 1);
  assertEquals((targets[0] as unknown as MockElement).tagName, "BODY");
});

test("resolveTargets queries selectors", () => {
  const doc = setup();
  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);

  const button = doc.createElement("button");
  const event = clickEvent(button);

  const targets = resolveTargets(".panel", event);

  assertEquals(targets.length, 1);
  assertEquals((targets[0] as unknown as MockElement).tagName, "DIV");
});

test("bridgeRequest swaps innerHTML by default", async () => {
  const doc = setup();
  mockFetch({ ok: true, text: "<p>loaded</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);

  const button = doc.createElement("button");
  const event = clickEvent(button);

  await bridgeRequest({ method: "GET", url: "/panel.html", target: ".panel", event });

  assertEquals(panel.innerHTML, "<p>loaded</p>");
  assertEquals(panel.hasAttribute("data-insular-bridge-requesting"), false);
});

test("bridgeRequest dispatches insular:render after swap", async () => {
  const doc = setup();
  mockFetch({ ok: true, text: "<p>loaded</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);

  let renderTarget: EventTarget | null = null;
  panel.addEventListener("insular:render", (event: Event) => {
    renderTarget = event.target;
  });

  const button = doc.createElement("button");
  const event = clickEvent(button);

  await bridgeRequest({ method: "GET", url: "/panel.html", target: ".panel", event });

  assertEquals((renderTarget as unknown as MockElement | null)?.tagName, "DIV");
});

test("bridgeRequest dispatches insular:bridge-error on failure", async () => {
  const doc = setup();
  mockFetchError("network error");

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);

  let errorDetail: unknown = null;
  panel.addEventListener("insular:bridge-error", (event: Event) => {
    errorDetail = (event as unknown as CustomEvent).detail;
  });

  const button = doc.createElement("button");
  const event = clickEvent(button);

  await bridgeRequest({ method: "GET", url: "/panel.html", target: ".panel", event });

  assertEquals(errorDetail !== null, true);
  assertEquals(panel.hasAttribute("data-insular-bridge-requesting"), false);
});

test("bridgeRequest supports append swap", async () => {
  const doc = setup();
  mockFetch({ ok: true, text: "<p>extra</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  panel.innerHTML = "<span>existing</span>";
  doc.body.appendChild(panel);

  const button = doc.createElement("button");
  const event = clickEvent(button);

  await bridgeRequest({
    method: "GET",
    url: "/extra.html",
    target: ".panel",
    swap: "append",
    event,
  });

  assertEquals(panel.innerHTML, "<span>existing</span><p>extra</p>");
});

test("get action performs a GET request", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);

  const button = doc.createElement("button");
  const event = clickEvent(button);

  get(event, ["/panel.html", ".panel", "innerHTML"]);
  await new Promise((resolve) => setTimeout(resolve, 0));

  assertEquals(calls.length, 1);
  assertEquals(calls[0].url, "/panel.html");
  assertEquals(calls[0].init.method, "GET");
  assertEquals(calls[0].headers["X-Insular-Bridge"], "1");
});

test("post action sends FormData for a form trigger", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

  const form = new MockHTMLFormElement();
  form.setAttribute("class", "contact");
  doc.body.appendChild(form);

  const event = clickEvent(form);
  post(event, ["/api/contact", ".contact", "innerHTML"]);
  await new Promise((resolve) => setTimeout(resolve, 0));

  assertEquals(calls.length, 1);
  assertEquals(calls[0].url, "/api/contact");
  assertEquals(calls[0].init.method, "POST");
  assertEquals(calls[0].init.body instanceof MockFormData, true);
  assertEquals(calls[0].headers["X-Insular-Bridge"], "1");
});

test("request action parses JSON options", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);

  const button = doc.createElement("button");
  const event = clickEvent(button);

  request(
    event,
    [JSON.stringify({ method: "DELETE", url: "/api/items/1", target: ".panel" })],
  );
  await new Promise((resolve) => setTimeout(resolve, 0));

  assertEquals(calls.length, 1);
  assertEquals(calls[0].url, "/api/items/1");
  assertEquals(calls[0].init.method, "DELETE");
  assertEquals(calls[0].headers["X-Insular-Bridge"], "1");
});

test("getComponent action sends X-Insular-Component header", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);

  const button = doc.createElement("button");
  const event = clickEvent(button);

  getComponent(event, ["/card.html", ".panel", "innerHTML"]);
  await new Promise((resolve) => setTimeout(resolve, 0));

  assertEquals(calls.length, 1);
  assertEquals(calls[0].init.method, "GET");
  assertEquals(calls[0].headers["X-Insular-Bridge"], "1");
  assertEquals(calls[0].headers["X-Insular-Component"], "true");
});

test("postComponent action sends FormData and X-Insular-Component header", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

  const form = new MockHTMLFormElement();
  form.setAttribute("class", "contact");
  doc.body.appendChild(form);

  const event = clickEvent(form);
  postComponent(event, ["/api/contact", ".contact", "innerHTML"]);
  await new Promise((resolve) => setTimeout(resolve, 0));

  assertEquals(calls.length, 1);
  assertEquals(calls[0].init.method, "POST");
  assertEquals(calls[0].init.body instanceof MockFormData, true);
  assertEquals(calls[0].headers["X-Insular-Bridge"], "1");
  assertEquals(calls[0].headers["X-Insular-Component"], "true");
});

test("putComponent action sends X-Insular-Component header", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  doc.body.appendChild(panel);

  const button = doc.createElement("button");
  const event = clickEvent(button);

  putComponent(event, ["/api/items/1", ".panel", "innerHTML"]);
  await new Promise((resolve) => setTimeout(resolve, 0));

  assertEquals(calls.length, 1);
  assertEquals(calls[0].init.method, "PUT");
  assertEquals(calls[0].headers["X-Insular-Bridge"], "1");
  assertEquals(calls[0].headers["X-Insular-Component"], "true");
});
