import "./polyfill.js";
import { defineComponent, state } from "../runtime";

type S = { kind: "a" };
const s = state<S>()({ initial: { kind: "a" }, variants: [{ kind: "a" }] });
export const Bad = defineComponent<S, S>({
  name: "bad-side-effect",
  state: s,
  transitions: {},
  render: () => null,
});
