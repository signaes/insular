/**
 * Tests for the salt bridge-links link/form interception layer.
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
import { mountBridgeLinks } from "../src/bridge-links.ts";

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
  (globalThis as unknown as Record<string, unknown>).location = {
    href: "http://localhost/",
  };
  (globalThis as unknown as Record<string, unknown>).Event = MockEvent;
  (globalThis as unknown as Record<string, unknown>).CustomEvent = MockCustomEvent;
  (globalThis as unknown as Record<string, unknown>).FormData = MockFormData;
  (globalThis as unknown as Record<string, unknown>).HTMLFormElement = MockHTMLFormElement;
  return doc;
}

function mockFetch(response: { ok: boolean; text: string; status?: number }) {
  const calls: { url: string; init: RequestInit }[] = [];

  (globalThis as unknown as Record<string, unknown>).fetch = (
    url: string,
    init: RequestInit,
  ) => {
    calls.push({ url, init });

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

function clickEvent(target: MockElement): Event {
  const event = new MockEvent("click", { bubbles: true });
  event.currentTarget = target as unknown as EventTarget;
  Object.assign(event, { button: 0 });
  return event as unknown as Event;
}

function submitEvent(target: MockElement): Event {
  const event = new MockEvent("submit", { bubbles: true });
  event.currentTarget = target as unknown as EventTarget;
  return event as unknown as Event;
}

test("mountBridgeLinks intercepts bridged link clicks", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>next</p>" });

  const link = doc.createElement("a");
  link.setAttribute("href", "/next");
  link.setAttribute("data-insular-bridge-link", "");
  doc.body.appendChild(link);

  mountBridgeLinks(doc as unknown as ParentNode);
  const event = clickEvent(link);
  link.dispatchEvent(event);

  await new Promise((resolve) => setTimeout(resolve, 0));

  assertEquals(calls.length, 1);
  assertEquals(calls[0].url, "http://localhost/next");
  assertEquals(calls[0].init.method, "GET");
  assertEquals(event.defaultPrevented, true);
});

test("mountBridgeLinks ignores non-left clicks", () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "" });

  const link = doc.createElement("a");
  link.setAttribute("href", "/next");
  link.setAttribute("data-insular-bridge-link", "");
  doc.body.appendChild(link);

  mountBridgeLinks(doc as unknown as ParentNode);
  const event = new MockEvent("click", { bubbles: true });
  Object.assign(event, { button: 1 });
  link.dispatchEvent(event as unknown as Event);

  assertEquals(calls.length, 0);
});

test("mountBridgeLinks ignores cross-origin links", () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "" });

  const link = doc.createElement("a");
  link.setAttribute("href", "https://example.com/");
  link.setAttribute("data-insular-bridge-link", "");
  doc.body.appendChild(link);

  mountBridgeLinks(doc as unknown as ParentNode);
  link.dispatchEvent(clickEvent(link));

  assertEquals(calls.length, 0);
});

test("mountBridgeLinks intercepts bridged form submissions", async () => {
  const doc = setup();
  const calls = mockFetch({ ok: true, text: "<p>ok</p>" });

  const form = new MockHTMLFormElement();
  form.setAttribute("action", "/api/contact");
  form.setAttribute("method", "post");
  form.setAttribute("data-insular-bridge-form", "");
  doc.body.appendChild(form);

  mountBridgeLinks(doc as unknown as ParentNode);
  const event = submitEvent(form);
  form.dispatchEvent(event);

  await new Promise((resolve) => setTimeout(resolve, 0));

  assertEquals(calls.length, 1);
  assertEquals(calls[0].url, "http://localhost/api/contact");
  assertEquals(calls[0].init.method, "POST");
  assertEquals(calls[0].init.body instanceof MockFormData, true);
  assertEquals(event.defaultPrevented, true);
});

test("mountBridgeLinks uses configured target and swap", async () => {
  const doc = setup();
  mockFetch({ ok: true, text: "<p>panel</p>" });

  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);

  const link = doc.createElement("a");
  link.setAttribute("href", "/panel");
  link.setAttribute(
    "data-insular-bridge-link",
    JSON.stringify({ target: "#panel", swap: "innerHTML" }),
  );
  doc.body.appendChild(link);

  mountBridgeLinks(doc as unknown as ParentNode);
  link.dispatchEvent(clickEvent(link));

  await new Promise((resolve) => setTimeout(resolve, 0));

  assertEquals(panel.innerHTML, "<p>panel</p>");
});
