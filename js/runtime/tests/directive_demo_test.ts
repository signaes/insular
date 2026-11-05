/**
 * Tests that a generated view using :if, :each, and interpolation renders
 * and re-renders correctly through the island runtime.
 *
 * The generated fixture view is wrapped with control buttons that call
 * `send` so the test can drive updates without event-listener directives,
 * which are out of scope for M8.3.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
import { createIsland, type IslandModule, none } from "../src/island.ts";
import { h } from "../src/vdom.ts";
import { MockDocument, MockElement } from "./dom-mock.ts";
import directiveView from "./fixtures/directive-demo-view.js";

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asElement(el: MockElement): Element {
  return el as unknown as Element;
}

interface Item {
  name: string;
}

interface Model {
  show: boolean;
  items: Item[];
  count: number;
}

type Msg =
  | { type: "toggle" }
  | { type: "add"; name: string }
  | { type: "inc" };

test("generated directive view renders and re-renders", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  const module: IslandModule<Record<string, never>, Model, Msg> = {
    init: () => [
      { show: true, items: [{ name: "a" }, { name: "b" }], count: 5 },
      none(),
    ],
    update: (msg, model) => {
      if (msg.type === "toggle") {
        return [{ ...model, show: !model.show }, none()];
      }
      if (msg.type === "add") {
        return [
          { ...model, items: [...model.items, { name: msg.name }] },
          none(),
        ];
      }
      return [{ ...model, count: model.count + 1 }, none()];
    },
    view: (model, send) =>
      h("div", { class: "demo-host" }, [
        directiveView(model, send),
        h(
          "button",
          { class: "toggle", onclick: () => send({ type: "toggle" }) },
          "toggle",
        ),
        h(
          "button",
          { class: "add", onclick: () => send({ type: "add", name: "c" }) },
          "add",
        ),
        h(
          "button",
          { class: "inc", onclick: () => send({ type: "inc" }) },
          "inc",
        ),
      ]),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  const findByClass = (scope: MockElement, cls: string): MockElement => {
    return scope.querySelectorAll(`.demo-host .${cls}`).find((el) =>
      el.className === cls
    ) as MockElement;
  };

  const initialDemo = findByClass(root, "demo");
  const initialList = initialDemo.querySelector("ul") as MockElement;

  assertEquals(initialDemo.querySelectorAll("p").length, 1);
  assertEquals(initialList.querySelectorAll("li").length, 2);
  assertEquals(initialDemo.querySelector("span")?.textContent, "5");

  const toggle = findByClass(root, "toggle");
  const add = findByClass(root, "add");
  const inc = findByClass(root, "inc");

  toggle.dispatchEvent(new Event("click"));
  const afterToggle = findByClass(root, "demo");
  assertEquals(afterToggle.querySelectorAll("p").length, 0);

  add.dispatchEvent(new Event("click"));
  const afterAdd = findByClass(root, "demo");
  const afterAddList = afterAdd.querySelector("ul") as MockElement;
  assertEquals(afterAddList.querySelectorAll("li").length, 3);

  inc.dispatchEvent(new Event("click"));
  const afterInc = findByClass(root, "demo");
  assertEquals(afterInc.querySelector("span")?.textContent, "6");
});
