import { defineComponent, state } from "../components/runtime";

type S = { kind: "a" } | { kind: "b" };
const s = state<S>()({ initial: { kind: "a" }, variants: [{ kind: "a" }, { kind: "b" }] });
const transitions = { go: () => ({ kind: "bogus" }) };
export const Bad = defineComponent<S, S>({
  name: "bad-transition",
  state: s,
  transitions,
  render: () => null,
});
