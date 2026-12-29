import fs from "node:fs";
import { defineComponent, state } from "../runtime";

type S = { kind: "a" };
const s = state<S>()({ initial: { kind: "a" }, variants: [{ kind: "a" }] });
export const Bad = defineComponent<S, S>({
  name: "bad-node-import",
  state: s,
  transitions: {},
  render: () => fs.existsSync("/tmp"),
});
