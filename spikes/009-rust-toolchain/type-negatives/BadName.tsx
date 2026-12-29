import { defineComponent, state } from "../components/runtime";

type S = { kind: "a" } | { kind: "b" };
const s = state<S>()({ initial: { kind: "a" }, variants: [{ kind: "a" }, { kind: "b" }] });
export const Bad = defineComponent<S, S>({
  state: s,
  transitions: {},
  render: () => null,
});
