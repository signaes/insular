import { defineComponent, state } from "../components/runtime";

type S = { kind: "a"; level: 1 | 2 } | { kind: "b" };
const s = state<S>()({
  initial: { kind: "a", level: 2 },
  variants: [{ kind: "a", level: 1 }, { kind: "b" }],
});
export const Bad = defineComponent<S, S>({
  name: "bad-initial",
  state: s,
  transitions: {},
  render: () => null,
});
