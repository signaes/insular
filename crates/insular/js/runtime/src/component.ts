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
  collectIslandRanges,
  createRangeRoot,
  parseIslandProps,
  rangeNodes,
  runIslandEvent,
  type EventRuntime,
  type IslandEvent,
  type IslandRangeGroup,
  type Listen,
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

/** Lifecycle hook names supported by TSX component descriptors. */
export type LifecycleName = "mount" | "updated" | "unmount";

/** Context passed to component lifecycle hooks. */
export interface LifecycleContext<Props, State> {
  readonly props: Props;
  readonly state: State;
  readonly root: Element;
  readonly dispatch: (action: string, arg?: unknown) => void;
}

/** Context passed to the updated lifecycle hook. */
export interface UpdatedLifecycleContext<Props, State> extends LifecycleContext<
  Props,
  State
> {
  readonly previousState: State;
}

/** Cleanup returned by a lifecycle hook. */
export type LifecycleCleanup = () => void;

/** Declarative lifecycle hooks on a TSX component. */
export interface LifecycleHooks<Props, State> {
  readonly mount?: (
    context: LifecycleContext<Props, State>,
  ) => void | LifecycleCleanup;
  readonly updated?: (
    context: UpdatedLifecycleContext<Props, State>,
  ) => void | LifecycleCleanup;
  readonly unmount?: (context: LifecycleContext<Props, State>) => void;
}

/** Declaration for one delegated event binding. */
export interface ComponentEventSpec {
  readonly action: string;
  readonly selector?: string;
}

/** Shorthand event declaration: a transition action name or an object. */
export type ComponentEventDeclaration = ComponentEventSpec | string;

/** Delegated event declarations keyed by event name. */
export type ComponentEvents = Readonly<
  Record<string, ComponentEventDeclaration>
>;

interface NormalizedComponentEvent {
  readonly event: string;
  readonly action: string;
  readonly selector?: string;
}

const SALT_EVENTS: readonly string[] = [
  "click",
  "input",
  "change",
  "keydown",
  "submit",
];

function normalizeComponentEvents(events: unknown): NormalizedComponentEvent[] {
  if (!isRecord(events)) {
    return [];
  }

  const specs: NormalizedComponentEvent[] = [];

  for (const event of Object.keys(events).sort()) {
    const value = events[event];
    const record = isRecord(value) ? value : undefined;
    const action =
      typeof value === "string"
        ? value
        : record && typeof record.action === "string"
          ? record.action
          : "";
    let selector: string | undefined;

    if (record && Object.hasOwn(record, "selector")) {
      if (typeof record.selector !== "string" || record.selector === "") {
        continue;
      }

      selector = record.selector;
    }

    if (!event || !action || SALT_EVENTS.includes(event)) {
      continue;
    }

    specs.push(selector ? { event, action, selector } : { event, action });
  }

  return specs;
}

function componentEventMessage(
  spec: NormalizedComponentEvent,
  event: Event,
): ActionMessage {
  const detail =
    Object.prototype.toString.call(event) === "[object CustomEvent]"
      ? (event as CustomEvent).detail
      : undefined;

  return detail === undefined
    ? { action: spec.action, event }
    : { action: spec.action, event, arg: detail };
}

function componentEventMatches(
  origin: Element | null,
  selector: string | undefined,
): boolean {
  if (!selector) {
    return true;
  }

  if (!origin) {
    return false;
  }

  try {
    return origin.closest?.(selector) != null;
  } catch {
    return false;
  }
}

/**
 * Run one lifecycle hook of a component descriptor with a dispatch adapter.
 */
export function lifecycleHook<Props, State>(
  component: Partial<Pick<TsxComponent<Props, State>, "lifecycle">>,
  name: LifecycleName,
  props: Props,
  state: State,
  previousState: State | undefined,
  root: Element,
  send: (message: ActionMessage) => void,
): void | LifecycleCleanup {
  const lifecycle = component.lifecycle as unknown;

  if (!isRecord(lifecycle)) {
    return undefined;
  }

  const hook = lifecycle[name];

  if (typeof hook !== "function") {
    return undefined;
  }

  const dispatchEvent = dispatchEventFor(root);
  const dispatch = (action: string, arg?: unknown) => {
    send(
      arg === undefined
        ? { action, event: dispatchEvent }
        : { action, arg, event: dispatchEvent },
    );
  };
  const context = { props, state, root, dispatch, previousState };
  const run = hook as (input: typeof context) => void | LifecycleCleanup;

  return run(context);
}

/**
 * Convert declared component events into delegated island listeners.
 */
export function componentEventListeners<Props, State>(
  component: Partial<Pick<TsxComponent<Props, State>, "events">>,
): Listen<ActionMessage>[] {
  return normalizeComponentEvents(component.events).map((spec) => ({
    tag: "on",
    event: spec.event,
    ...(spec.selector ? { selector: spec.selector } : {}),
    closest: true,
    capture: true,
    msg: (event: Event) => componentEventMessage(spec, event),
  }));
}

function bindComponentEvents<Props, State>(
  component: Partial<Pick<TsxComponent<Props, State>, "events">>,
  root: Element,
  dispatch: (message: ActionMessage) => void,
): () => void {
  const cleanups: (() => void)[] = [];

  for (const spec of normalizeComponentEvents(component.events)) {
    const listener = (event: Event) => {
      if (
        !componentEventMatches(event.target as Element | null, spec.selector)
      ) {
        return;
      }

      dispatch(componentEventMessage(spec, event));
    };

    root.addEventListener(spec.event, listener, true);
    cleanups.push(() => root.removeEventListener(spec.event, listener, true));
  }

  return () => {
    for (const cleanup of cleanups) {
      cleanup();
    }
  };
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

    case "broadcast":
      return { tag: "broadcast", name: effect.name, detail: effect.detail };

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
  readonly lifecycle?: LifecycleHooks<Props, State>;
  readonly events?: ComponentEvents;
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

function dispatchEventFor(root: Element): Event {
  return {
    type: "insular:dispatch",
    target: root,
    currentTarget: root,
    preventDefault: () => {},
    stopPropagation: () => {},
  } as unknown as Event;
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

interface ComponentRange {
  readonly start: Node;
  readonly end: Node;
  readonly parent: Element;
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
  return mountTsxWithRange(component, root, props, options, null);
}

function mountTsxWithRange<Props, State>(
  component: TsxComponent<Props, State>,
  root: Element,
  props: Props,
  options: MountOptions,
  range: ComponentRange | null,
): MountedComponent<State> {
  const doc = options.doc ?? document;
  let { props: userProps, state } = seedIslandState(component, props);
  let prevView: VNode = null;
  let trapCleanup: (() => void) | null = null;
  const pendingCleanups: (() => void)[] = [];
  let destroyed = false;
  let runtime: EventRuntime<ActionMessage>;
  let mountCleanup: (() => void) | null = null;
  const updateCleanups: (() => void)[] = [];
  const bounds = range ? { start: range.start, end: range.end } : undefined;
  const hasServerContent = () =>
    range
      ? rangeNodes(range.start, range.end).length > 0
      : Boolean(root.firstChild);

  const clearPending = () => {
    for (const cleanup of pendingCleanups.splice(0)) {
      cleanup();
    }
  };

  const runCleanup = (cleanup: (() => void) | null) => {
    if (cleanup) {
      cleanup();
    }
  };

  // Splice first so a cleanup that triggers another update cannot drop the
  // cleanups queued by that nested update.
  const clearUpdateCleanups = () => {
    for (const cleanup of updateCleanups.splice(0)) {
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

    const previousState = state;
    const event = message.event ?? dispatchEventFor(root);
    const result = transition({
      state,
      props: userProps,
      event,
      ...(message.arg !== undefined ? { arg: message.arg } : {}),
    });
    const outcome = transitionOutcome(result);
    const isNoOp =
      outcome.kind === "state" &&
      outcome.state === previousState &&
      outcome.effects.length === 0;

    if (!isNoOp) {
      clearPending();
    }

    if (outcome.kind === "bridge") {
      if (options.onBridge) {
        options.onBridge(outcome.bridge, event);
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
      clearUpdateCleanups();
      const cleanup = lifecycleHook(
        component,
        "updated",
        userProps,
        state,
        previousState,
        root,
        dispatch,
      );

      if (cleanup) {
        updateCleanups.push(cleanup);
      }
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

    if (options.hydrate && prevView === null && !range) {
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
    } else if (options.hydrate && prevView === null && hasServerContent()) {
      prevView = view;
      syncFocusTrap();
      root.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
      return;
    }

    patchChildren(
      range ? range.parent : root,
      view ? [view] : [],
      prevView ? [prevView] : [],
      doc,
      bounds,
    );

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

  const cleanupSalt = delegateSalt(root, SALT_EVENTS, handleSalt);
  const cleanupEvents = bindComponentEvents(component, root, dispatch);

  render();
  mountCleanup =
    lifecycleHook(
      component,
      "mount",
      userProps,
      state,
      undefined,
      root,
      dispatch,
    ) ?? null;

  return {
    getState: () => state,
    render,
    destroy: () => {
      if (destroyed) {
        return;
      }

      destroyed = true;
      lifecycleHook(
        component,
        "unmount",
        userProps,
        state,
        undefined,
        root,
        dispatch,
      );
      clearUpdateCleanups();
      runCleanup(mountCleanup);
      mountCleanup = null;
      clearPending();
      cleanupSalt();
      cleanupEvents();

      if (trapCleanup) {
        trapCleanup();
        trapCleanup = null;
      }

      if (range) {
        for (const node of rangeNodes(range.start, range.end)) {
          if (node.parentNode === range.parent) {
            range.parent.removeChild(node);
          }
        }
      } else {
        while (root.firstChild) {
          root.removeChild(root.firstChild);
        }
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

function readAutoMountProps<Props>(root: Element, name: string): Props | null {
  const parsed = parseIslandProps(
    root.getAttribute("data-insular-props") || root.getAttribute("data-props"),
  );

  if (!parsed.ok) {
    console.error(
      `insular: invalid props for island "${name}": ${parsed.error.message}`,
    );
    return null;
  }

  return parsed.value as Props;
}

/**
 * Auto-mount TSX components whose roots carry
 * `data-insular-component="<name>"`, where `<name>` selects an entry in
 * `components`. Wrapper-free island ranges marked by the runtime comments are
 * grouped and mounted as one component. Props come from `data-insular-props`,
 * falling back to `data-props` when the former is absent or empty; malformed
 * props are logged and the root is skipped, matching `mountOne`.
 */
export function autoMountTsxIslands<Props, State>(
  components: Readonly<Record<string, TsxComponent<Props, State>>>,
  options: MountOptions = {},
): AutoMountResult<State> {
  const doc = options.doc ?? document;
  const mounted: MountedComponent<State>[] = [];
  // Snapshot the mountable roots before any mount patches the DOM: mounting a
  // parent component removes nested component roots, which would otherwise
  // clear their parent link and make hasComponentAncestor miss them.
  const roots: Array<{
    root: Element;
    name: string;
    component: TsxComponent<Props, State>;
  }> = [];
  const rangeRoots = new Set<Element>();
  const rangeGroups: IslandRangeGroup[] = collectIslandRanges(
    doc as unknown as ParentNode,
  );

  for (const group of rangeGroups) {
    for (const item of group.roots) {
      rangeRoots.add(item);
    }

    const first = group.roots[0];

    if (!first) {
      continue;
    }

    const name =
      first.getAttribute("data-insular-component") ??
      first.getAttribute("data-insular-island");
    const component = name ? components[name] : undefined;
    const parent = group.start.parentNode;

    if (!name || !component || !parent || parent.nodeType !== 1) {
      continue;
    }

    const props = readAutoMountProps<Props>(first, name);

    if (!props) {
      continue;
    }

    const adapter = createRangeRoot(group.start, group.end, parent as Element);

    mounted.push(
      mountTsxWithRange(component, adapter, props, options, {
        start: group.start,
        end: group.end,
        parent: parent as Element,
      }),
    );
  }

  for (const node of Array.from(
    doc.querySelectorAll("[data-insular-component]"),
  )) {
    const root = node as unknown as Element;
    const name = root.getAttribute("data-insular-component");

    if (!name || hasComponentAncestor(root) || rangeRoots.has(root)) {
      continue;
    }

    const component = components[name];

    if (!component) {
      continue;
    }

    roots.push({ root, name, component });
  }

  for (const { root, name, component } of roots) {
    const props = readAutoMountProps<Props>(root, name);

    if (!props) {
      continue;
    }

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
