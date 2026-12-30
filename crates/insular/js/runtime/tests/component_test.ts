/**
 * Tests for the TSX island component runtime.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
import {
  autoMountTsxIslands,
  hydrationMismatch,
  mountTsxComponent,
} from "../src/component.ts";
import type { TsxComponent } from "../src/component.ts";
import { MockDocument, MockElement, MockEvent } from "./dom-mock.ts";
import { h } from "../src/vdom.ts";

type Props = { label: string };
type State = { kind: "idle"; count: number };

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asElement(el: unknown): Element {
  return el as Element;
}

function makeComponent(): TsxComponent<Props, State> {
  return {
    name: "counter-card",
    state: {
      initial: { kind: "idle", count: 0 },
      variants: [{ kind: "idle", count: 0 }],
    },
    transitions: {
      increment: ({ state }) => ({ kind: "idle", count: state.count + 1 }),
      open: () => ({
        bridge: {
          target: "#panel",
          swap: "innerHTML",
          history: "push",
          url: "/panel",
        },
      }),
    },
    render: ({ props, state }) =>
      h("section", { class: ["card", state.count > 0 && "card--active"] }, [
        h("p", { class: "label" }, props.label),
        h(
          "button",
          {
            type: "button",
            salt: { click: "increment" },
            "data-focus-key": "inc",
          },
          String(state.count),
        ),
        h("button", { type: "button", salt: { click: "open" } }, "Open"),
      ]),
  };
}

test("mountTsxComponent renders, dispatches salt actions and keeps focus", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const mounted = mountTsxComponent(
    makeComponent(),
    asElement(root),
    { label: "Contador" },
    { doc: asDoc(doc) },
  );
  assertEquals(root.textContent, "Contador0Open");

  const section = root.firstChild as unknown as MockElement;
  const first = section.querySelectorAll("button")[0];
  first.focus();
  const click = new MockEvent("click", { bubbles: true });
  first.dispatchEvent(click);
  assertEquals(mounted.getState().count, 1);
  assertEquals(root.textContent, "Contador1Open");
  assertEquals(
    doc.activeElement === section.querySelectorAll("button")[0],
    true,
  );
  mounted.destroy();
  assertEquals(root.childNodes.length, 0);
});

test("bridge transitions emit insular:bridge and call onBridge", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const events: unknown[] = [];
  root.addEventListener("insular:bridge", (event) => {
    events.push((event as CustomEvent).detail);
  });
  const mounted = mountTsxComponent(
    makeComponent(),
    asElement(root),
    { label: "x" },
    { doc: asDoc(doc) },
  );
  const section = root.firstChild as unknown as MockElement;
  const open = section.querySelectorAll("button")[1];
  open.dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(events.length, 1);
  assertEquals(events[0], {
    target: "#panel",
    swap: "innerHTML",
    history: "push",
    url: "/panel",
  });

  mounted.destroy();
  const bridged: unknown[] = [];
  const mountedWithCallback = mountTsxComponent(
    makeComponent(),
    asElement(root),
    { label: "y" },
    { doc: asDoc(doc), onBridge: (command) => bridged.push(command) },
  );
  const secondSection = root.firstChild as unknown as MockElement;
  secondSection
    .querySelectorAll("button")[1]
    .dispatchEvent(new MockEvent("click", { bubbles: true }));
  assertEquals(bridged.length, 1);
  mountedWithCallback.destroy();
});

test("hydration mismatch reports differing markup and not matching markup", () => {
  assertEquals(
    hydrationMismatch("<div>\n <p>a</p>\n</div>", "<div><p>a</p></div>"),
    null,
  );
  assertEquals(hydrationMismatch("<p>a</p>", "<p>b</p>"), {
    expected: "<p>b</p>",
    actual: "<p>a</p>",
  });

  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  root.appendChild(doc.createTextNode("wrong"));
  const mismatches: unknown[] = [];
  root.addEventListener("insular:hydration-mismatch", (event) => {
    mismatches.push((event as CustomEvent).detail);
  });
  const mounted = mountTsxComponent(
    makeComponent(),
    asElement(root),
    { label: "x" },
    { doc: asDoc(doc), hydrate: true },
  );
  assertEquals(mismatches.length, 1);
  mounted.destroy();

  const probeRoot = doc.createElement("div");
  doc.body.appendChild(probeRoot);
  const probe = mountTsxComponent(
    makeComponent(),
    asElement(probeRoot),
    { label: "x" },
    { doc: asDoc(doc) },
  );
  const serverNode = probeRoot.firstChild?.cloneNode(true);
  probe.destroy();
  const matchingRoot = doc.createElement("div");
  doc.body.appendChild(matchingRoot);
  if (serverNode) {
    matchingRoot.appendChild(serverNode);
  }
  const mismatchEvents: unknown[] = [];
  matchingRoot.addEventListener("insular:hydration-mismatch", (event) => {
    mismatchEvents.push(event);
  });
  const hydrateMounted = mountTsxComponent(
    makeComponent(),
    asElement(matchingRoot),
    { label: "x" },
    { doc: asDoc(doc), hydrate: true },
  );
  assertEquals(mismatchEvents.length, 0);
  hydrateMounted.destroy();
});

test("focus trap selector installs modal keyboard handling and restores on destroy", () => {
  const doc = new MockDocument();
  const outside = doc.createElement("button");
  doc.body.appendChild(outside);
  outside.focus();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const component: TsxComponent<Props, State> = {
    ...makeComponent(),
    render: ({ props }) =>
      h("div", { id: "dialog", "data-modal": "true" }, [
        h("button", { type: "button" }, "A"),
        h("input", { type: "text" }),
        h("p", {}, props.label),
      ]),
  };
  let escapes = 0;
  const mounted = mountTsxComponent(
    component,
    asElement(root),
    { label: "modal" },
    {
      doc: asDoc(doc),
      focusTrapSelector: "#dialog",
      onEscape: () => {
        escapes += 1;
      },
    },
  );
  const dialog = root.querySelector("#dialog");
  assertEquals(Boolean(dialog), true);
  assertEquals(
    doc.activeElement === dialog?.querySelectorAll("button")[0],
    true,
  );

  const event = new MockEvent("keydown", { cancelable: true }) as unknown as {
    key: string;
    shiftKey: boolean;
  };
  event.key = "Tab";
  event.shiftKey = false;
  dialog?.dispatchEvent(event as unknown as Event);
  assertEquals(
    doc.activeElement === dialog?.querySelectorAll("input")[0],
    true,
  );
  event.key = "Escape";
  dialog?.dispatchEvent(event as unknown as Event);
  assertEquals(escapes, 1);
  mounted.destroy();
  assertEquals(doc.activeElement === outside, true);
});

test("autoMountTsxIslands mounts roots by component name with JSON props", () => {
  const doc = new MockDocument();
  const first = doc.createElement("div");
  first.setAttribute("data-insular-component", "counter-card");
  first.setAttribute("data-props", '{"label":"A"}');
  const second = doc.createElement("div");
  second.setAttribute("data-insular-component", "counter-card");
  second.setAttribute("data-props", "not json");
  const missing = doc.createElement("div");
  missing.setAttribute("data-insular-component", "unknown");
  const unnamed = doc.createElement("div");
  unnamed.setAttribute("data-insular-component", "");
  doc.body.appendChild(first);
  doc.body.appendChild(second);
  doc.body.appendChild(missing);
  doc.body.appendChild(unnamed);
  const result = autoMountTsxIslands(
    { "counter-card": makeComponent() },
    { doc: asDoc(doc) },
  );
  assertEquals(result.mounted.length, 2);
  assertEquals(first.textContent, "A0Open");
  assertEquals(second.textContent, "0Open");
  assertEquals(missing.textContent, "");
  result.destroy();
  assertEquals(first.childNodes.length, 0);
});

test("mountTsxComponent forwards keydown salt transitions with the key", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const keys: string[] = [];
  const component: TsxComponent<{ label: string }, { kind: string }> = {
    name: "dialog",
    state: {
      initial: { kind: "idle" },
      variants: [{ kind: "idle" }],
    },
    transitions: {
      escape: ({ state, event }) => {
        keys.push((event as KeyboardEvent).key);
        return { kind: state.kind === "idle" ? "closed" : "idle" };
      },
    },
    render: ({ state }) =>
      h("div", { salt: { keydown: "escape" } }, state.kind),
  };
  const mounted = mountTsxComponent(
    component,
    asElement(root),
    { label: "x" },
    { doc: asDoc(doc) },
  );
  const view = root.firstChild as unknown as MockElement;
  const event = new MockEvent("keydown", {
    bubbles: true,
    cancelable: true,
  }) as unknown as { key: string };
  event.key = "Escape";
  view.dispatchEvent(event as unknown as Event);
  assertEquals(keys, ["Escape"]);
  assertEquals(root.textContent, "closed");
  mounted.destroy();
});
