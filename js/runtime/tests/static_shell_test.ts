/**
 * Tests that a generated static-shell view renders markup matching the
 * server-rendered component.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
import { createIsland, none, type IslandModule } from "../src/island.ts";
import { MockDocument, MockElement } from "./dom-mock.ts";
import staticView from "./fixtures/static-shell-view.js";

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asElement(el: MockElement): Element {
  return el as unknown as Element;
}

Deno.test("generated static-shell view renders matching markup", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  interface Props {}
  interface Model {}
  type Msg = never;

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{}, none()],
    update: (_msg, model) => [model, none()],
    view: staticView,
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  assertEquals(
    root.innerHTML,
    '<article class="counter" data-testid="static-shell">' +
      '<button disabled="">-</button><span>0</span></article>',
  );
});
