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
  const ChevronRight: (props: Record<string, unknown>) => JSX.Element;
}

export type TransitionResult<State> = State | { bridge: { target: string; swap: string; history: string; url: string } };

export function defineComponent<Props, State>(spec: {
  name: string;
  state: { initial: State; variants: readonly State[] };
  transitions: Record<string, (ctx: { state: State; props: Props; event: any }) => TransitionResult<State>>;
  render: (ctx: { props: Props; state: State }) => unknown;
}) {
  return spec;
}
