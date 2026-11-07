/**
 * Tests for the salt bridge-stream SSE fragment update layer.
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
import { mountBridgeStreams } from "../src/bridge-stream.ts";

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

  dispatchMessage(data: string): void {
    const event = new MockEvent("message", { bubbles: false }) as unknown as Event;
    Object.assign(event, { data });
    for (const handler of this.listeners.get("message") ?? []) {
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
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Event = MockEvent;
  (globalThis as unknown as Record<string, unknown>).CustomEvent = MockCustomEvent;
  (globalThis as unknown as Record<string, unknown>).EventSource = MockEventSource;
  return doc;
}

test("mountBridgeStreams opens an EventSource per binding", () => {
  const doc = setup();

  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  doc.body.appendChild(el);

  mountBridgeStreams(doc as unknown as ParentNode);

  assertEquals(MockEventSource.instances.length, 1);
  assertEquals(MockEventSource.instances[0].url, "/events");
});

test("mountBridgeStreams does not duplicate bindings", () => {
  const doc = setup();

  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  doc.body.appendChild(el);

  mountBridgeStreams(doc as unknown as ParentNode);
  mountBridgeStreams(doc as unknown as ParentNode);

  assertEquals(MockEventSource.instances.length, 1);
});

test("bridge-stream swaps HTML into the bound element by default", () => {
  const doc = setup();

  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  doc.body.appendChild(el);

  mountBridgeStreams(doc as unknown as ParentNode);
  MockEventSource.instances[0].dispatchMessage(JSON.stringify({ html: "<p>hi</p>" }));

  assertEquals(el.innerHTML, "<p>hi</p>");
});

test("bridge-stream resolves target selectors", () => {
  const doc = setup();

  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);

  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  doc.body.appendChild(el);

  mountBridgeStreams(doc as unknown as ParentNode);
  MockEventSource.instances[0].dispatchMessage(
    JSON.stringify({ target: "#panel", html: "<span>x</span>" }),
  );

  assertEquals(panel.innerHTML, "<span>x</span>");
});

test("bridge-stream dispatches insular:render after swap", () => {
  const doc = setup();

  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  doc.body.appendChild(el);

  let renderTarget: EventTarget | null = null;
  el.addEventListener("insular:render", (event: Event) => {
    renderTarget = event.target;
  });

  mountBridgeStreams(doc as unknown as ParentNode);
  MockEventSource.instances[0].dispatchMessage(JSON.stringify({ html: "<p>hi</p>" }));

  assertEquals((renderTarget as unknown as MockElement | null)?.tagName, "DIV");
});

test("bridge-stream supports append swap", () => {
  const doc = setup();

  const el = doc.createElement("div");
  el.setAttribute("data-insular-bridge-stream", "/events");
  el.innerHTML = "<span>existing</span>";
  doc.body.appendChild(el);

  mountBridgeStreams(doc as unknown as ParentNode);
  MockEventSource.instances[0].dispatchMessage(
    JSON.stringify({ html: "<p>extra</p>", swap: "append" }),
  );

  assertEquals(el.innerHTML, "<span>existing</span><p>extra</p>");
});
