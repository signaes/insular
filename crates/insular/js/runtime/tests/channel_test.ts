/**
 * Tests for the cross-island channel and broadcast effect.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
import {
  effectEvents,
  mountTsxComponent,
  seedIslandState,
  transitionOutcome,
  type ActionMessage,
  type TsxComponent,
} from "../src/component.ts";
import { broadcast } from "../src/effects.ts";
import { createIsland, none, type IslandModule } from "../src/island.ts";
import { publish, subscribe } from "../src/channel.ts";
import { h } from "../src/vdom.ts";
import { MockDocument, MockElement, MockEvent } from "./dom-mock.ts";

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asElement(el: MockElement): Element {
  return el as unknown as Element;
}

test("publish delivers to subscribed listeners in order and isolates channels", () => {
  const log: string[] = [];
  const offA = subscribe<{ id: number }>("selection", (detail) => {
    log.push(`a:${detail.id}`);
  });
  const offB = subscribe<{ id: number }>("selection", (detail) => {
    log.push(`b:${detail.id}`);
  });
  const offOther = subscribe("other", () => {
    log.push("other");
  });

  publish("selection", { id: 1 });
  publish("missing", { id: 2 });
  publish("selection", { id: 3 });
  publish("other");
  assertEquals(log, ["a:1", "b:1", "a:3", "b:3", "other"]);

  offA();
  offA();
  publish("selection", { id: 4 });
  assertEquals(log, ["a:1", "b:1", "a:3", "b:3", "other", "b:4"]);
  offB();
  offOther();
  publish("selection", { id: 5 });
  assertEquals(log.length, 6);
});

test("listeners removed during publish do not break the current snapshot", () => {
  const log: number[] = [];
  const off = subscribe<number>("step", (detail) => {
    log.push(detail);
    off();
  });
  const offSecond = subscribe<number>("step", (detail) => {
    log.push(detail * 10);
  });

  publish("step", 2);
  publish("step", 3);
  assertEquals(log, [2, 20, 30]);
  offSecond();
});

test("listener errors are reported and do not stop other listeners", () => {
  const errors: string[] = [];
  const original = console.error;
  console.error = (...args: unknown[]) => {
    errors.push(args.map(String).join(" "));
  };
  const log: number[] = [];
  const offBad = subscribe<number>("errors", () => {
    throw new Error("boom");
  });
  const offGood = subscribe<number>("errors", (detail) => {
    log.push(detail);
  });

  try {
    publish("errors", 9);
  } finally {
    console.error = original;
    offBad();
    offGood();
  }

  assertEquals(log, [9]);
  assertEquals(errors.length, 1);
  assertEquals(errors[0].startsWith("island channel listener failed:"), true);
});

test("broadcast constructor and effect conversion preserve payloads", () => {
  assertEquals(broadcast("selection", { id: 4 }), {
    t: "broadcast",
    name: "selection",
    detail: { id: 4 },
  });
  assertEquals(broadcast("selection"), {
    t: "broadcast",
    name: "selection",
  });
  assertEquals(effectEvents([broadcast("selection", { id: 4 })]), {
    tag: "broadcast",
    name: "selection",
    detail: { id: 4 },
  });
});

type CounterState = { readonly count: number };

const broadcaster: TsxComponent<Record<string, never>, CounterState> = {
  name: "source",
  state: { initial: { count: 0 }, variants: [{ count: 0 }] },
  events: { select: "select" },
  transitions: {
    select: ({ state }) => ({
      state: { count: state.count + 1 },
      effects: [broadcast("selection", { id: state.count + 1 })],
    }),
  },
  render: ({ state }) => h("p", {}, String(state.count)),
};

test.each<{ readonly name: string; readonly path: string }>([
  { name: "mountTsxComponent path", path: "component" },
  { name: "created island module path", path: "island" },
])("$name executes broadcast effects through the channel", ({ path }) => {
  const log: unknown[] = [];
  const off = subscribe("selection", (detail) => log.push(detail));
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);

  try {
    if (path === "component") {
      const mounted = mountTsxComponent(
        broadcaster,
        asElement(root),
        {},
        { doc: asDoc(doc) },
      );

      root.dispatchEvent(new MockEvent("select", { bubbles: true }));
      assertEquals(root.textContent, "1");
      mounted.destroy();
    } else {
      const module: IslandModule<
        Record<string, never>,
        {
          readonly props: Record<string, never>;
          readonly state: CounterState;
        },
        ActionMessage
      > = {
        init: (props) => [seedIslandState(broadcaster, props), none()],
        update: (msg, model) => {
          const outcome = transitionOutcome(
            broadcaster.transitions[msg.action]({
              state: model.state,
              props: model.props,
              event: msg.event as Event,
            }),
          );

          return [
            outcome.kind === "state"
              ? { ...model, state: outcome.state }
              : model,
            outcome.kind === "bridge"
              ? none()
              : {
                  tag: "batch" as const,
                  events: [
                    {
                      tag: "broadcast" as const,
                      name: "selection",
                      detail: { id: outcome.state.count },
                    },
                  ],
                },
          ];
        },
        view: (model) =>
          broadcaster.render({ props: model.props, state: model.state }),
        listen: () => [
          {
            tag: "on",
            event: "select",
            capture: true,
            msg: () => ({ action: "select", event: new MockEvent("select") }),
          },
        ],
      };
      createIsland(module, asElement(root), {}, asDoc(doc));
      root.dispatchEvent(new MockEvent("select", { bubbles: true }));
      assertEquals(root.textContent, "1");
    }
  } finally {
    off();
  }

  assertEquals(log, [{ id: 1 }]);
});
