import { defineComponent, state } from "../components/runtime";

type S = { kind: "collapsed" } | { kind: "expanded"; open: boolean };
const spec = state<S>()({
  initial: { kind: "collapsed" },
  variants: [{ kind: "collapsed" }],
});
export const Bad = defineComponent<{ label: string }, S>({
  name: "bad-variant",
  state: spec,
  transitions: {},
  render: () => null,
});
