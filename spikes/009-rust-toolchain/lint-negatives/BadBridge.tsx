import {
  defineComponent,
  state,
  type RenderCtx,
  type Transitions,
} from "./runtime";

// oxlint-disable-next-line no-unused-vars
declare const h: (tag: string, props: Record<string, unknown> | null, ...children: unknown[]) => unknown;

export type CounterState =
  | { kind: "idle" }
  | { kind: "active"; count: number };

export type Props = { label: string; tone?: string };

export const counterState = state<CounterState>()({
  initial: { kind: "idle" },
  variants: [
    { kind: "idle" },
    { kind: "active", count: 0 },
    { kind: "active", count: 2 },
  ],
});

const transitions = {
  increment: ({ state }: { state: CounterState }) =>
    state.kind === "active"
      ? { kind: "active", count: state.count + 1 }
      : { kind: "active", count: 1 },
  reset: () => ({ kind: "idle" }),
} satisfies Transitions<Props, CounterState>;

const render = ({ props, state }: RenderCtx<Props, CounterState>) => {
  const active = state.kind === "active";
  const count = active ? state.count : 0;
  return (
    <section
      class={["counter-card", active && "counter-card--active"]}
      data-tone={props.tone ?? "neutral"}
    >
      <p class="counter-card-label">{props.label}</p>
      <span class="counter-card-count">{count}</span>
      <button type="button" class="counter-card-next" salt={{ click: "increment" }}
      bridge={{ target: "#x", swap: "bogus", history: "push" }}>Incrementar</button>
    </section>
  );
};

export const CounterCard = defineComponent<Props, CounterState>({
  name: "counter-card",
  state: counterState,
  transitions,
  render,
});

export default CounterCard;
