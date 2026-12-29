import {
  defineComponent,
  state,
  type RenderCtx,
  type Transitions,
} from "./runtime";

// oxlint-disable-next-line no-unused-vars
declare const h: (tag: string, props: Record<string, unknown> | null, ...children: unknown[]) => unknown;

export type TypeTagState = { kind: "idle" };
export type Props = { label: string };

export const typeTagState = state<TypeTagState>()({
  initial: { kind: "idle" },
  variants: [{ kind: "idle" }],
});

const transitions = {} satisfies Transitions<Props, TypeTagState>;

const render = ({ props }: RenderCtx<Props, TypeTagState>) => (
  <span class="type-tag">{props.label}</span>
);

export const TypeTag = defineComponent<Props, TypeTagState>({
  name: "type-tag",
  state: typeTagState,
  transitions,
  render,
});

export default TypeTag;
