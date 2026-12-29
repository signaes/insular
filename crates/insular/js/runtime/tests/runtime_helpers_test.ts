/**
 * Tests for delegated events, focus helpers and drag reorder utilities.
 *
 * @module
 */

import { assert, assertEquals } from "./assert.ts";
import {
  dragReorderIndexes,
  installDragReorder,
  moveItem,
} from "../src/drag.ts";
import {
  delegateSalt,
  parseBridgeAttribute,
  parseSaltBinding,
} from "../src/events.ts";
import {
  focusableElements,
  installFocusTrap,
  nextFocusTarget,
  rectInside,
  scrollIntoViewSafe,
} from "../src/focus.ts";
import { MockDocument, MockElement, MockEvent } from "./dom-mock.ts";

function asElement(el: MockElement): Element {
  return el as unknown as Element;
}

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

test("parseSaltBinding parses action-only and argument payloads", () => {
  assertEquals(parseSaltBinding('{"a":["toggle"]}'), { action: "toggle" });
  assertEquals(parseSaltBinding('{"a":["focusLeaf",{"index":2}]}'), {
    action: "focusLeaf",
    arg: { index: 2 },
  });
  assertEquals(parseSaltBinding(null), null);
  assertEquals(parseSaltBinding("not json"), null);
  assertEquals(parseSaltBinding('{"a":[]}'), null);
  assertEquals(parseSaltBinding('{"a":[1]}'), null);
});

test("parseBridgeAttribute validates required fields and optional url", () => {
  assertEquals(
    parseBridgeAttribute(
      '{"target":"#main","swap":"innerHTML","history":"push"}',
    ),
    { target: "#main", swap: "innerHTML", history: "push" },
  );
  assertEquals(
    parseBridgeAttribute(
      '{"target":"#main","swap":"outerHTML","history":"replace","url":"/next"}',
    ),
    { target: "#main", swap: "outerHTML", history: "replace", url: "/next" },
  );
  assertEquals(parseBridgeAttribute(null), null);
  assertEquals(parseBridgeAttribute("nope"), null);
  assertEquals(parseBridgeAttribute('{"target":"#main"}'), null);
});

test("delegateSalt dispatches parsed bindings from closest salt element", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  const child = doc.createElement("span");
  const button = doc.createElement("button");
  button.setAttribute(
    "data-insular-salt-click",
    '{"a":["increment",{"by":2}]}',
  );
  button.appendChild(child);
  root.appendChild(button);
  doc.body.appendChild(root);
  const received: string[] = [];
  const cleanup = delegateSalt(
    asElement(root),
    ["click"],
    (binding, _event, element) => {
      received.push(
        `${binding.action}:${JSON.stringify(binding.arg)}:${element === asElement(button)}`,
      );
    },
  );
  const event = new MockEvent("click", { bubbles: true });
  child.dispatchEvent(event);

  assertEquals(received, ['increment:{"by":2}:true']);
  cleanup();
  received.length = 0;
  child.dispatchEvent(event);
  assertEquals(received, []);
});

test("delegateSalt ignores events outside salt bindings or malformed bindings", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  const plain = doc.createElement("span");
  root.appendChild(plain);
  doc.body.appendChild(root);
  const received: string[] = [];
  const cleanup = delegateSalt(asElement(root), ["click"], (binding) => {
    received.push(binding.action);
  });
  const event = new MockEvent("click", { bubbles: true });
  event.target = asElement(plain) as unknown as EventTarget;
  root.dispatchEvent(event);
  plain.setAttribute("data-insular-salt-click", "bad json");
  root.dispatchEvent(event);
  assertEquals(received, []);
  cleanup();
});

test("focusableElements collects enabled controls and tabindex elements", () => {
  const doc = new MockDocument();
  const container = doc.createElement("section");
  const link = doc.createElement("a");
  link.setAttribute("href", "/x");
  const anchorWithoutHref = doc.createElement("a");
  const disabled = doc.createElement("button");
  disabled.setAttribute("disabled", "");
  const input = doc.createElement("input");
  const custom = doc.createElement("div");
  custom.setAttribute("tabindex", "0");
  const negative = doc.createElement("div");
  negative.setAttribute("tabindex", "-1");
  container.appendChild(link);
  container.appendChild(anchorWithoutHref);
  container.appendChild(disabled);
  container.appendChild(input);
  container.appendChild(custom);
  container.appendChild(negative);

  const focusables = focusableElements(container as unknown as ParentNode);
  assertEquals(
    focusables.map((el) => (el as unknown as MockElement).tagName),
    ["A", "INPUT", "DIV"],
  );
});

test("nextFocusTarget wraps in both directions and handles empty lists", () => {
  const doc = new MockDocument();
  const first = doc.createElement("button");
  const second = doc.createElement("button");
  const elements = [first, second] as unknown as HTMLElement[];
  assertEquals(nextFocusTarget([], null, false), null);
  assertEquals(nextFocusTarget(elements, null, false) === elements[0], true);
  assertEquals(nextFocusTarget(elements, null, true) === elements[1], true);
  assertEquals(
    nextFocusTarget(elements, elements[1], false) === elements[0],
    true,
  );
  assertEquals(
    nextFocusTarget(elements, elements[0], true) === elements[1],
    true,
  );
  assertEquals(
    nextFocusTarget(elements, elements[0], false) === elements[1],
    true,
  );
});

test("installFocusTrap cycles Tab, handles Escape and restores focus", () => {
  const doc = new MockDocument();
  const outside = doc.createElement("button");
  doc.body.appendChild(outside);
  outside.focus();
  const container = doc.createElement("div");
  const first = doc.createElement("button");
  const second = doc.createElement("input");
  container.appendChild(first);
  container.appendChild(second);
  doc.body.appendChild(container);
  let escaped = 0;
  const cleanup = installFocusTrap(asElement(container), {
    doc: asDoc(doc),
    onEscape: () => {
      escaped += 1;
    },
  });
  assertEquals(doc.activeElement === first, true);

  const tab = (shiftKey: boolean, key = "Tab") => {
    const event = new MockEvent("keydown", { cancelable: true }) as unknown as {
      key: string;
      shiftKey: boolean;
      defaultPrevented: boolean;
    };
    event.key = key;
    event.shiftKey = shiftKey;
    container.dispatchEvent(event as unknown as Event);
    return event;
  };
  const forward = tab(false);
  assertEquals(forward.defaultPrevented, true);
  assertEquals(doc.activeElement === second, true);
  tab(false);
  assertEquals(doc.activeElement === first, true);
  tab(true);
  assertEquals(doc.activeElement === second, true);
  tab(false, "Escape");
  assertEquals(escaped, 1);
  tab(false, "Enter");
  cleanup();
  assertEquals(doc.activeElement === outside, true);
});

test("installFocusTrap handles containers without focusables", () => {
  const doc = new MockDocument();
  const container = doc.createElement("div");
  doc.body.appendChild(container);
  const cleanup = installFocusTrap(asElement(container), {
    doc: asDoc(doc),
    restoreFocus: false,
  });
  const event = new MockEvent("keydown", { cancelable: true }) as unknown as {
    key: string;
    defaultPrevented: boolean;
  };
  event.key = "Tab";
  container.dispatchEvent(event as unknown as Event);
  assertEquals(event.defaultPrevented, true);
  cleanup();
});

test("rectInside and scrollIntoViewSafe respect visibility and reduced motion", () => {
  const container = { top: 0, bottom: 100, left: 0, right: 100 };
  assertEquals(
    rectInside(container, { top: 10, bottom: 20, left: 10, right: 20 }),
    true,
  );
  assertEquals(
    rectInside(container, { top: -10, bottom: 20, left: 10, right: 20 }),
    false,
  );

  let scrolled: ScrollIntoViewOptions | undefined;
  const target = {
    getBoundingClientRect: () => ({
      top: 200,
      bottom: 220,
      left: 0,
      right: 10,
    }),
    scrollIntoView: (options?: ScrollIntoViewOptions) => {
      scrolled = options;
    },
    ownerDocument: {
      defaultView: {
        matchMedia: () => ({ matches: false }),
      },
    },
  };
  const containerObj = {
    getBoundingClientRect: () => container,
  };
  const requested = scrollIntoViewSafe(target as unknown as Element, {
    container: containerObj as unknown as Element,
    doc: target.ownerDocument as unknown as Document,
  });
  assertEquals(requested, true);
  assertEquals(scrolled, { block: "nearest", behavior: "smooth" });

  const visible = {
    getBoundingClientRect: () => ({ top: 10, bottom: 20, left: 10, right: 20 }),
    scrollIntoView: () => {
      throw new Error("should not scroll");
    },
    ownerDocument: target.ownerDocument,
  };
  assertEquals(
    scrollIntoViewSafe(visible as unknown as Element, {
      container: containerObj as unknown as Element,
      doc: target.ownerDocument as unknown as Document,
    }),
    false,
  );

  let reducedBehavior: unknown;
  const reduced = {
    getBoundingClientRect: () => target.getBoundingClientRect(),
    scrollIntoView: (options?: ScrollIntoViewOptions) => {
      reducedBehavior = options?.behavior;
    },
    ownerDocument: {
      defaultView: { matchMedia: () => ({ matches: true }) },
    },
  };
  scrollIntoViewSafe(reduced as unknown as Element, {
    doc: reduced.ownerDocument as unknown as Document,
  });
  assertEquals(reducedBehavior, "auto");
});

test("drag helpers move items and compute valid reorders", () => {
  assertEquals(moveItem(["a", "b", "c"], 0, 2), ["b", "c", "a"]);
  assertEquals(moveItem(["a", "b", "c"], 2, 0), ["c", "a", "b"]);
  assertEquals(moveItem(["a", "b"], -1, 0), ["a", "b"]);
  assertEquals(moveItem(["a", "b"], 0, 0), ["a", "b"]);
  assertEquals(moveItem(["a", "b"], 0, 5), ["a", "b"]);
  assertEquals(dragReorderIndexes(0, 2), { from: 0, to: 2 });
  assertEquals(dragReorderIndexes(null, 2), null);
  assertEquals(dragReorderIndexes(1, 1), null);
  assertEquals(dragReorderIndexes(-1, 0), null);
  assert(true);
});

test("installDragReorder delegates dragstart/drop and cleans up", () => {
  const doc = new MockDocument();
  const container = doc.createElement("ul");
  const first = doc.createElement("li");
  first.setAttribute("data-item", "a");
  const handle = doc.createElement("span");
  handle.setAttribute("data-handle", "true");
  const second = doc.createElement("li");
  second.setAttribute("data-item", "b");
  second.appendChild(handle);
  container.appendChild(first);
  container.appendChild(second);
  doc.body.appendChild(container);
  const reorders: string[] = [];
  const cleanup = installDragReorder(asElement(container), {
    itemSelector: "[data-item]",
    handleSelector: "[data-handle]",
    onReorder: (from, to) => reorders.push(`${from}->${to}`),
  });
  second.addEventListener("dragstart", (event) => event.preventDefault?.());
  container.dispatchEvent(new MockEvent("dragover", { cancelable: true }));
  handle.dispatchEvent(new MockEvent("dragstart", { bubbles: true }));
  first.dispatchEvent(new MockEvent("drop", { bubbles: true }));
  assertEquals(reorders, ["1->0"]);
  cleanup();
  handle.dispatchEvent(new MockEvent("dragstart", { bubbles: true }));
  first.dispatchEvent(new MockEvent("drop", { bubbles: true }));
  assertEquals(reorders, ["1->0"]);
  container.dispatchEvent(new MockEvent("dragend", { bubbles: true }));
});
