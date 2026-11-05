/**
 * Tests for the salt client runtime.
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
import { mount, type Scope, registry } from "../src/mod.ts";

function mountMock(scope: MockElement): void {
  mount(scope as unknown as Scope, registry);
}

function setup(): MockDocument {
  const doc = new MockDocument();
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Event = MockEvent;
  (globalThis as unknown as Record<string, unknown>).CustomEvent = MockCustomEvent;
  return doc;
}

function saltAttr(
  event: string,
  value: { m: string[]; f: string[]; a: unknown[] },
): [string, string] {
  return [`data-insular-salt-${event}`, JSON.stringify(value)];
}

function keyEvent(type: string, key: string): Event {
  const event = new MockEvent(type);
  Object.assign(event, { key });
  return event as unknown as Event;
}

test("toggle action flips a class", () => {
  const doc = setup();
  const menu = doc.createElement("div");
  menu.setAttribute("class", "menu");
  doc.body.appendChild(menu);

  const button = doc.createElement("button");
  const [name, val] = saltAttr("click", {
    m: [],
    f: [],
    a: ["toggle", ".menu", "open"],
  });
  button.setAttribute(name, val);
  doc.body.appendChild(button);

  mountMock(doc.body);

  assertEquals(menu.classList.contains("open"), false);
  button.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(menu.classList.contains("open"), true);
  button.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(menu.classList.contains("open"), false);
});

test("show and hide actions toggle the hidden attribute", () => {
  const doc = setup();
  const panel = doc.createElement("div");
  panel.setAttribute("class", "panel");
  panel.setAttribute("hidden", "");
  doc.body.appendChild(panel);

  const showBtn = doc.createElement("button");
  showBtn.setAttribute(...saltAttr("click", { m: [], f: [], a: ["show", ".panel"] }));
  doc.body.appendChild(showBtn);

  const hideBtn = doc.createElement("button");
  hideBtn.setAttribute(...saltAttr("click", { m: [], f: [], a: ["hide", ".panel"] }));
  doc.body.appendChild(hideBtn);

  mountMock(doc.body);

  assertEquals(panel.hasAttribute("hidden"), true);
  showBtn.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(panel.hasAttribute("hidden"), false);
  hideBtn.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(panel.hasAttribute("hidden"), true);
});

test("add-class and remove-class actions", () => {
  const doc = setup();
  const box = doc.createElement("div");
  box.setAttribute("class", "box");
  doc.body.appendChild(box);

  const addBtn = doc.createElement("button");
  addBtn.setAttribute(
    ...saltAttr("click", { m: [], f: [], a: ["add-class", ".box", "active"] }),
  );
  doc.body.appendChild(addBtn);

  const removeBtn = doc.createElement("button");
  removeBtn.setAttribute(
    ...saltAttr("click", { m: [], f: [], a: ["remove-class", ".box", "active"] }),
  );
  doc.body.appendChild(removeBtn);

  mountMock(doc.body);

  addBtn.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(box.classList.contains("active"), true);
  removeBtn.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(box.classList.contains("active"), false);
});

test("send action dispatches insular:message with kind and payload", () => {
  const doc = setup();
  const form = doc.createElement("form");
  form.setAttribute("class", "form");
  doc.body.appendChild(form);

  const button = doc.createElement("button");
  button.setAttribute(
    ...saltAttr("click", {
      m: ["prevent-default"],
      f: [],
      a: ["send", ".form", "save", "draft"],
    }),
  );
  doc.body.appendChild(button);

  mountMock(doc.body);

  let detail: unknown = null;
  form.addEventListener("insular:message", (event) => {
    detail = (event as unknown as MockCustomEvent).detail;
  });

  button.dispatchEvent(new Event("click", { bubbles: true, cancelable: true }));

  assertEquals(detail, { kind: "save", payload: ["draft"] });
});

test("send targets multiple selectors without duplicates", () => {
  const doc = setup();
  const a = doc.createElement("div");
  a.setAttribute("class", "a target");
  doc.body.appendChild(a);
  const b = doc.createElement("div");
  b.setAttribute("class", "b target");
  doc.body.appendChild(b);

  const button = doc.createElement("button");
  button.setAttribute(
    ...saltAttr("click", {
      m: [],
      f: [],
      a: ["send", [".a", ".target"], "ping"],
    }),
  );
  doc.body.appendChild(button);

  mountMock(doc.body);

  let count = 0;
  a.addEventListener("insular:message", () => {
    count += 1;
  });
  b.addEventListener("insular:message", () => {
    count += 1;
  });

  button.dispatchEvent(new Event("click", { bubbles: true }));

  assertEquals(count, 2);
});

test("prevent-default modifier", () => {
  const doc = setup();
  const button = doc.createElement("button");
  button.setAttribute(
    ...saltAttr("click", { m: ["prevent-default"], f: [], a: [] }),
  );
  doc.body.appendChild(button);

  mountMock(doc.body);

  let event: Event | null = null;
  button.addEventListener("click", (e) => {
    event = e;
  });

  button.dispatchEvent(new Event("click", { cancelable: true }));

  assertEquals(event !== null, true);
  assertEquals((event as unknown as MockEvent).defaultPrevented, true);
});

test("stop-propagation modifier", () => {
  const doc = setup();
  const parent = doc.createElement("div");
  const child = doc.createElement("button");
  child.setAttribute(
    ...saltAttr("click", { m: ["stop-propagation"], f: [], a: [] }),
  );
  parent.appendChild(child);
  doc.body.appendChild(parent);

  mountMock(doc.body);

  let parentReceived = false;
  parent.addEventListener("click", () => {
    parentReceived = true;
  });

  child.dispatchEvent(new Event("click", { bubbles: true }));

  assertEquals(parentReceived, false);
});

test("stop-immediate-propagation modifier", () => {
  const doc = setup();
  const button = doc.createElement("button");
  button.setAttribute(
    ...saltAttr("click", { m: ["stop-immediate-propagation"], f: [], a: [] }),
  );
  doc.body.appendChild(button);

  mountMock(doc.body);

  let secondReceived = false;
  button.addEventListener("click", () => {
    secondReceived = true;
  });

  button.dispatchEvent(new Event("click", { bubbles: true }));

  assertEquals(secondReceived, false);
});

test("keyboard filter matches esc", () => {
  const doc = setup();
  const input = doc.createElement("input");
  input.setAttribute(
    ...saltAttr("keydown", { m: [], f: ["esc"], a: ["send", ".target", "close"] }),
  );
  doc.body.appendChild(input);

  const target = doc.createElement("div");
  target.setAttribute("class", "target");
  doc.body.appendChild(target);

  mountMock(doc.body);

  let received = false;
  target.addEventListener("insular:message", () => {
    received = true;
  });

  input.dispatchEvent(keyEvent("keydown", "Escape"));
  assertEquals(received, true);
});

test("keyboard filter with modifier", () => {
  const doc = setup();
  const input = doc.createElement("input");
  input.setAttribute(
    ...saltAttr("keydown", {
      m: ["prevent-default"],
      f: ["ctrl", "s"],
      a: ["send", ".target", "save"],
    }),
  );
  doc.body.appendChild(input);

  const target = doc.createElement("div");
  target.setAttribute("class", "target");
  doc.body.appendChild(target);

  mountMock(doc.body);

  let received = false;
  target.addEventListener("insular:message", () => {
    received = true;
  });

  const event = new MockEvent("keydown", { cancelable: true });
  Object.assign(event, { key: "s", ctrlKey: true });
  input.dispatchEvent(event as unknown as Event);

  assertEquals(received, true);
});
