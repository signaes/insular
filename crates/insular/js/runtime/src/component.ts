/**
 * Runtime for TSX-authored island components: mount, dispatch salt actions to
 * transitions, emit bridge commands, preserve focus through patches and report
 * hydration mismatches.
 *
 * @module
 */

import { create, patchChildren } from "./diffpatch.ts";
import type { Effect } from "./effects.ts";
import { delegateSalt } from "./events.ts";
import type { BridgeCommand, SaltBinding } from "./events.ts";
import { installFocusTrap } from "./focus.ts";
import {
  batch,
  parseIslandProps,
  runIslandEvent,
  type EventRuntime,
  type IslandEvent,
} from "./island.ts";
import { flatten } from "./vdom.ts";
import type { VNode } from "./vdom.ts";

/** Context passed to TSX component transitions. */
export interface TransitionContext<Props, State> {
  readonly state: State;
  readonly props: Props;
  readonly event: Event;
  readonly arg?: unknown;
}

/** Props split into user props and the seeded island state. */
export interface SeededIsland<Props, State> {
  readonly props: Props;
  readonly state: State;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

export function seedIslandState<Props, State>(
  component: Partial<Pick<TsxComponent<Props, State>, "state">>,
  props: Props,
): SeededIsland<Props, State> {
  const spec = component.state;
  const initial = (spec ? spec.initial : null) as State;

  if (!spec || !isRecord(props) || !Object.hasOwn(props, "state")) {
    return { props, state: initial };
  }

  const { state: seeded, ...rest } = props;

  return {
    props: rest as Props,
    state: (seeded === undefined ? initial : seeded) as State,
  };
}

/** A transition result: the next state, optionally with effects, or bridge. */
export type TransitionResult<State> =
  | State
  | { readonly state: State; readonly effects?: readonly Effect[] }
  | { readonly bridge: BridgeCommand; readonly effects?: readonly Effect[] };

/** Normalized transition result: a state or bridge command plus effects. */
export type TransitionOutcome<State> =
  | {
      readonly kind: "state";
      readonly state: State;
      readonly effects: readonly Effect[];
    }
  | {
      readonly kind: "bridge";
      readonly bridge: BridgeCommand;
      readonly effects: readonly Effect[];
    };

/** Message exchanged between a TSX component and its island adapter. */
export interface ActionMessage {
  readonly action: string;
  readonly arg?: unknown;
  readonly event?: Event;
}

function readEffects(raw: unknown): readonly Effect[] {
  return Array.isArray(raw) ? (raw as readonly Effect[]) : [];
}

/**
 * Split a transition result into its state or bridge outcome and effects.
 *
 * A wrapper is recognized by its own `state` or `bridge` key; plain state
 * objects therefore must not carry a top-level `state` or `bridge` key.
 */
export function transitionOutcome<State>(
  result: TransitionResult<State>,
): TransitionOutcome<State> {
  const record = result as Record<string, unknown>;
  const has = (key: string) => isRecord(result) && Object.hasOwn(record, key);

  if (has("bridge")) {
    return {
      kind: "bridge",
      bridge: record.bridge as BridgeCommand,
      effects: readEffects(record.effects),
    };
  }

  if (has("state")) {
    return {
      kind: "state",
      state: record.state as State,
      effects: readEffects(record.effects),
    };
  }

  return { kind: "state", state: result as State, effects: [] };
}

function effectEvent(effect: Effect): IslandEvent<ActionMessage> {
  if (!isRecord(effect) || typeof effect.t !== "string") {
    return { tag: "none" };
  }

  switch (effect.t) {
    case "focus":
      return effect.select
        ? { tag: "focus", selector: effect.selector, select: true }
        : { tag: "focus", selector: effect.selector };

    case "scrollIntoView":
      return effect.block
        ? {
            tag: "scrollIntoView",
            selector: effect.selector,
            block: effect.block,
          }
        : { tag: "scrollIntoView", selector: effect.selector };

    case "after":
      return {
        tag: "after",
        ms: effect.ms,
        msg:
          effect.arg === undefined
            ? { action: effect.action }
            : { action: effect.action, arg: effect.arg },
      };

    case "animationend":
      return {
        tag: "animationend",
        selector: effect.selector,
        msg: { action: effect.action },
      };

    case "request":
      return {
        tag: "request",
        url: effect.url,
        target: effect.target,
        swap: effect.swap ?? "innerHTML",
        history: effect.history ?? "none",
        ...(effect.method ? { method: effect.method } : {}),
        ...(effect.form ? { form: effect.form } : {}),
        ...(effect.onDone ? { done: { action: effect.onDone } } : {}),
        ...(effect.onError ? { fail: { action: effect.onError } } : {}),
      };

    case "history":
      return { tag: "history", url: effect.url, mode: effect.mode };

    case "storage":
      return effect.value === undefined
        ? {
            tag: "storage",
            area: effect.area,
            op: effect.op,
            key: effect.key,
          }
        : {
            tag: "storage",
            area: effect.area,
            op: effect.op,
            key: effect.key,
            value: effect.value,
          };

    case "emit":
      return { tag: "emit", name: effect.name, detail: effect.detail };

    default:
      return { tag: "none" };
  }
}

/** Convert declared effects into one island event (none/batch). */
export function effectEvents(
  effects: readonly Effect[],
): IslandEvent<ActionMessage> {
  const events: IslandEvent<ActionMessage>[] = [];

  for (const effect of effects) {
    const event = effectEvent(effect);

    if (event.tag !== "none") {
      events.push(event);
    }
  }

  if (events.length === 0) {
    return { tag: "none" };
  }

  return events.length === 1 ? events[0] : batch(events);
}

/** Convert a normalized transition outcome into its island event. */
export function transitionEvent<State>(
  outcome: TransitionOutcome<State>,
): IslandEvent<ActionMessage> {
  const effects = effectEvents(outcome.effects);

  if (outcome.kind === "state") {
    return effects;
  }

  const bridge: IslandEvent<ActionMessage> = {
    tag: "emit",
    name: "insular:bridge",
    detail: outcome.bridge,
  };

  return effects.tag === "none" ? bridge : batch([bridge, effects]);
}

/** Define a typed component state spec. */
export function state<State>() {
  return <
    const Spec extends {
      readonly initial: State;
      readonly variants: readonly State[];
    },
  >(
    spec: Spec,
  ): Spec => spec;
}

/** Builder for TSX component descriptors. */
export function defineComponent<Props, State>(
  options: TsxComponent<Props, State>,
): TsxComponent<Props, State> {
  return options;
}

/** TSX component descriptor (as produced by defineComponent). */
export interface TsxComponent<Props, State> {
  readonly name: string;
  readonly state: {
    readonly initial: State;
    readonly variants: readonly State[];
  };
  readonly transitions: Record<
    string,
    (ctx: TransitionContext<Props, State>) => TransitionResult<State>
  >;
  readonly render: (ctx: {
    readonly props: Props;
    readonly state: State;
  }) => VNode;
}

/** Result of auto-mounting every island root in a document. */
export interface AutoMountResult<State> {
  readonly mounted: MountedComponent<State>[];
  readonly destroy: () => void;
}

/** Hydration mismatch details emitted on `insular:hydration-mismatch`. */
export interface HydrationMismatch {
  readonly expected: string;
  readonly actual: string;
}

/** Options for mounting a TSX component as an island. */
export interface MountOptions {
  readonly doc?: Document;
  readonly hydrate?: boolean;
  readonly focusTrapSelector?: string;
  readonly onEscape?: () => void;
  readonly onBridge?: (command: BridgeCommand, event: Event) => void;
}

/** Handle returned by {@link mountTsxComponent}. */
export interface MountedComponent<State> {
  readonly getState: () => State;
  readonly render: () => void;
  readonly destroy: () => void;
}

function normalizeMarkup(html: string): string {
  return html.replace(/>\s+</g, "><").replace(/\s+/g, " ").trim();
}

function nodeHtml(vnode: VNode, doc: Document): string {
  return flatten(vnode ? [vnode] : [])
    .map((item) => {
      const node = create(item, doc);

      if (!node) {
        return "";
      }

      const element = node as Partial<Element>;

      return typeof element.outerHTML === "string"
        ? element.outerHTML
        : (node.textContent ?? "");
    })
    .join("");
}

/** Compare client markup against server-rendered HTML markup. */
export function hydrationMismatch(
  serverHtml: string,
  expectedHtml: string,
): HydrationMismatch | null {
  if (normalizeMarkup(serverHtml) === normalizeMarkup(expectedHtml)) {
    return null;
  }

  return { expected: expectedHtml, actual: serverHtml };
}

/**
 * Mount a TSX component descriptor onto a DOM root.
 */
export function mountTsxComponent<Props, State>(
  component: TsxComponent<Props, State>,
  root: Element,
  props: Props,
  options: MountOptions = {},
): MountedComponent<State> {
  const doc = options.doc ?? document;
  let { props: userProps, state } = seedIslandState(component, props);
  let prevView: VNode = null;
  let trapCleanup: (() => void) | null = null;
  const pendingCleanups: (() => void)[] = [];
  let destroyed = false;
  let runtime: EventRuntime<ActionMessage>;

  const clearPending = () => {
    for (const cleanup of pendingCleanups.splice(0)) {
      cleanup();
    }
  };

  const dispatch = (message: ActionMessage) => {
    if (destroyed) {
      return;
    }

    const transition = component.transitions[message.action];

    if (!transition) {
      return;
    }

    clearPending();
    const result = transition({
      state,
      props: userProps,
      event: message.event as Event,
      ...(message.arg !== undefined ? { arg: message.arg } : {}),
    });
    const outcome = transitionOutcome(result);

    if (outcome.kind === "bridge") {
      if (options.onBridge) {
        options.onBridge(outcome.bridge, message.event as Event);
      } else {
        root.dispatchEvent(
          new CustomEvent("insular:bridge", {
            bubbles: true,
            detail: outcome.bridge,
          }),
        );
      }
    } else {
      state = outcome.state;
      render();
    }

    runIslandEvent(effectEvents(outcome.effects), runtime);
  };

  runtime = {
    root,
    doc,
    send: (message) => dispatch(message),
    onCleanup: (cleanup) => {
      pendingCleanups.push(cleanup);
    },
  };

  const render = () => {
    const view = component.render({ props: userProps, state });

    if (options.hydrate && prevView === null) {
      const mismatch = hydrationMismatch(
        (root as Partial<Element>).innerHTML ?? "",
        nodeHtml(view, doc),
      );

      if (mismatch) {
        root.dispatchEvent(
          new CustomEvent("insular:hydration-mismatch", {
            bubbles: true,
            detail: mismatch,
          }),
        );
      } else if (root.firstChild) {
        prevView = view;
        syncFocusTrap();
        root.dispatchEvent(
          new CustomEvent("insular:render", { bubbles: true }),
        );
        return;
      }
    }

    patchChildren(root, view ? [view] : [], prevView ? [prevView] : [], doc);

    prevView = view;
    syncFocusTrap();
    root.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
  };

  const syncFocusTrap = () => {
    if (!options.focusTrapSelector) {
      return;
    }

    const target = root.querySelector(options.focusTrapSelector);

    if (target && !trapCleanup) {
      trapCleanup = installFocusTrap(target, {
        doc,
        ...(options.onEscape ? { onEscape: options.onEscape } : {}),
      });
    } else if (!target && trapCleanup) {
      trapCleanup();
      trapCleanup = null;
    }
  };

  const handleSalt = (binding: SaltBinding, event: Event, element: Element) => {
    const synthetic = {
      currentTarget: element,
      target: event.target ?? element,
      dataset: (element as HTMLElement).dataset ?? {},
      preventDefault: () => event.preventDefault(),
      key: (event as KeyboardEvent).key,
    } as unknown as Event;

    dispatch({
      action: binding.action,
      event: synthetic,
      ...(binding.arg !== undefined ? { arg: binding.arg } : {}),
    });
  };

  const cleanupSalt = delegateSalt(
    root,
    ["click", "input", "change", "keydown", "submit"],
    handleSalt,
  );

  render();

  return {
    getState: () => state,
    render,
    destroy: () => {
      destroyed = true;
      clearPending();
      cleanupSalt();

      if (trapCleanup) {
        trapCleanup();
        trapCleanup = null;
      }

      while (root.firstChild) {
        root.removeChild(root.firstChild);
      }

      prevView = null;
    },
  };
}

function hasComponentAncestor(root: Element): boolean {
  const parent = root.parentElement;

  return Boolean(
    parent?.closest?.("[data-insular-component], [data-insular-island]"),
  );
}

/** Auto-mount TSX components using `data-insular-props` or `data-props`. */
export function autoMountTsxIslands<Props, State>(
  components: Readonly<Record<string, TsxComponent<Props, State>>>,
  options: MountOptions = {},
): AutoMountResult<State> {
  const doc = options.doc ?? document;
  const mounted: MountedComponent<State>[] = [];

  for (const node of Array.from(
    doc.querySelectorAll("[data-insular-component]"),
  )) {
    const root = node as unknown as Element;
    const name = root.getAttribute("data-insular-component");

    if (!name || hasComponentAncestor(root)) {
      continue;
    }

    const component = components[name];

    if (!component) {
      continue;
    }

    const parsed = parseIslandProps(
      root.getAttribute("data-insular-props") ||
        root.getAttribute("data-props"),
    );
    const props = (parsed.ok ? parsed.value : {}) as Props;

    mounted.push(mountTsxComponent(component, root, props, options));
  }

  return {
    mounted,
    destroy: () => {
      for (const mount of mounted) {
        mount.destroy();
      }
    },
  };
}
