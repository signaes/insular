/**
 * Tests for salt scope target resolution.
 *
 * @module
 */

import { assertEquals } from "../../runtime/tests/assert.ts";
import { MockDocument, MockElement, MockEvent } from "../../runtime/tests/dom-mock.ts";
import { resolveTargets } from "../src/targets.ts";
import * as parent from "../src/scopes/parent.ts";
import * as closest from "../src/scopes/closest.ts";
import * as children from "../src/scopes/children.ts";
import * as siblings from "../src/scopes/siblings.ts";

function setup(): MockDocument {
  const doc = new MockDocument();
  (globalThis as unknown as Record<string, unknown>).document = doc;
  (globalThis as unknown as Record<string, unknown>).Element = MockElement;
  return doc;
}

function registerScopes(): void {
  (globalThis as unknown as Record<string, unknown>).__insularScopeRegistry = {
    parent: parent.resolveParent,
    closest: closest.resolveClosest,
    children: children.resolveChildren,
    siblings: siblings.resolveSiblings,
  };
}

function clickEvent(target: MockElement): Event {
  const event = new MockEvent("click", { bubbles: true });
  event.currentTarget = target as unknown as EventTarget;
  return event as unknown as Event;
}

function scopeTarget(kind: string, selector?: string): unknown {
  return {
    _salt_scope: {
      kind,
      selector,
    },
  };
}

test("resolveTargets resolves parent scope without selector", () => {
  const doc = setup();
  registerScopes();

  const menu = doc.createElement("div");
  menu.setAttribute("class", "menu");
  doc.body.appendChild(menu);

  const button = doc.createElement("button");
  menu.appendChild(button);

  const targets = resolveTargets(scopeTarget("parent"), clickEvent(button));

  assertEquals(targets.length, 1);
  assertEquals((targets[0] as unknown as MockElement).tagName, "DIV");
});

test("resolveTargets resolves parent scope with selector", () => {
  const doc = setup();
  registerScopes();

  const menu = doc.createElement("div");
  menu.setAttribute("class", "menu");
  doc.body.appendChild(menu);

  const button = doc.createElement("button");
  menu.appendChild(button);

  const targets = resolveTargets(scopeTarget("parent", ".menu"), clickEvent(button));

  assertEquals(targets.length, 1);
  assertEquals((targets[0] as unknown as MockElement).tagName, "DIV");
});

test("resolveTargets resolves closest scope without selector", () => {
  const doc = setup();
  registerScopes();

  const button = doc.createElement("button");
  doc.body.appendChild(button);

  const targets = resolveTargets(scopeTarget("closest"), clickEvent(button));

  assertEquals(targets.length, 1);
  assertEquals((targets[0] as unknown as MockElement).tagName, "BUTTON");
});

test("resolveTargets resolves closest scope with selector", () => {
  const doc = setup();
  registerScopes();

  const menu = doc.createElement("div");
  menu.setAttribute("class", "menu");
  doc.body.appendChild(menu);

  const button = doc.createElement("button");
  menu.appendChild(button);

  const targets = resolveTargets(scopeTarget("closest", ".menu"), clickEvent(button));

  assertEquals(targets.length, 1);
  assertEquals((targets[0] as unknown as MockElement).tagName, "DIV");
});

test("resolveTargets resolves children scope without selector", () => {
  const doc = setup();
  registerScopes();

  const menu = doc.createElement("div");
  const first = doc.createElement("span");
  const second = doc.createElement("span");
  menu.appendChild(first);
  menu.appendChild(second);
  doc.body.appendChild(menu);

  const targets = resolveTargets(scopeTarget("children"), clickEvent(menu));

  assertEquals(targets.length, 2);
  assertEquals((targets[0] as unknown as MockElement).tagName, "SPAN");
  assertEquals((targets[1] as unknown as MockElement).tagName, "SPAN");
});

test("resolveTargets resolves children scope with selector", () => {
  const doc = setup();
  registerScopes();

  const menu = doc.createElement("div");
  const active = doc.createElement("span");
  active.setAttribute("class", "active");
  const inactive = doc.createElement("span");
  menu.appendChild(active);
  menu.appendChild(inactive);
  doc.body.appendChild(menu);

  const targets = resolveTargets(scopeTarget("children", ".active"), clickEvent(menu));

  assertEquals(targets.length, 1);
  assertEquals((targets[0] as unknown as MockElement).tagName, "SPAN");
});

test("resolveTargets resolves siblings scope without selector", () => {
  const doc = setup();
  registerScopes();

  const menu = doc.createElement("div");
  const first = doc.createElement("span");
  const button = doc.createElement("button");
  const second = doc.createElement("span");
  menu.appendChild(first);
  menu.appendChild(button);
  menu.appendChild(second);
  doc.body.appendChild(menu);

  const targets = resolveTargets(scopeTarget("siblings"), clickEvent(button));

  assertEquals(targets.length, 2);
  assertEquals((targets[0] as unknown as MockElement).tagName, "SPAN");
  assertEquals((targets[1] as unknown as MockElement).tagName, "SPAN");
});

test("resolveTargets resolves siblings scope with selector", () => {
  const doc = setup();
  registerScopes();

  const menu = doc.createElement("div");
  const first = doc.createElement("span");
  first.setAttribute("class", "item");
  const button = doc.createElement("button");
  const second = doc.createElement("span");
  menu.appendChild(first);
  menu.appendChild(button);
  menu.appendChild(second);
  doc.body.appendChild(menu);

  const targets = resolveTargets(scopeTarget("siblings", ".item"), clickEvent(button));

  assertEquals(targets.length, 1);
  assertEquals((targets[0] as unknown as MockElement).tagName, "SPAN");
});

test("resolveTargets returns empty for unknown scope kind", () => {
  const doc = setup();
  registerScopes();

  const button = doc.createElement("button");
  doc.body.appendChild(button);

  const targets = resolveTargets(scopeTarget("ancestor"), clickEvent(button));

  assertEquals(targets.length, 0);
});
