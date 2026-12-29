declare global {
  namespace JSX {
    interface IntrinsicElements {
      [elem: string]: Record<string, unknown>;
    }
    interface Element {}
    interface ElementChildrenAttribute {
      children: {};
    }
  }
}

export type BridgeCommand = {
  bridge: { target: string; swap: string; history: string; url: string };
};

export type TransitionCtx<Props, State> = {
  props: Props;
  state: State;
  event: Event;
};

export type Transitions<Props, State> = Record<
  string,
  (ctx: TransitionCtx<Props, State>) => State | BridgeCommand
>;

export type RenderCtx<Props, State> = { props: Props; state: State };

type KindOf<T> = T extends { kind: infer K } ? K : never;

type MissingKinds<State, Variants extends readonly unknown[]> = Exclude<
  KindOf<State>,
  KindOf<Variants[number]>
>;

type CoveredVariants<State, Variants extends readonly State[]> =
  MissingKinds<State, Variants> extends never ? Variants : never;

export interface StateSpec<State> {
  readonly initial: State;
  readonly variants: readonly State[];
  readonly __state?: State;
}

/** Declare a state union's initial value and matrix variants with compile-time coverage checks. */
export function state<State extends { kind: string }>() {
  return function spec<const Variants extends readonly State[], const Initial extends State>(input: {
    initial: Initial & (Initial extends Variants[number] ? Initial : never);
    variants: Variants & CoveredVariants<State, Variants>;
  }): StateSpec<State> {
    if (!input.variants.some((variant) => JSON.stringify(variant) === JSON.stringify(input.initial))) {
      throw new Error("state.initial must be one of state.variants");
    }
    return input as unknown as StateSpec<State>;
  };
}

export interface Component<Props, State> {
  readonly name: string;
  readonly state: StateSpec<State>;
  readonly transitions: Transitions<Props, State>;
  readonly render: (ctx: RenderCtx<Props, State>) => unknown;
}

/** Tie render, state spec, transitions and name into one component descriptor. */
export function defineComponent<Props, State>(spec: {
  name: string;
  state: StateSpec<State>;
  transitions: Transitions<Props, State>;
  render: (ctx: RenderCtx<Props, State>) => unknown;
}): Component<Props, State> {
  if (!spec.name.trim()) throw new Error("defineComponent requires a non-empty name");
  return spec;
}
