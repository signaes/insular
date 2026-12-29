import {
  defineComponent,
  state,
  type RenderCtx,
  type Transitions,
} from "./runtime";

// oxlint-disable-next-line no-unused-vars
declare const h: (tag: string, props: Record<string, unknown> | null, ...children: unknown[]) => unknown;

export type PriceTagState = { kind: "idle" };
export type Props = { label: string; amountCents: number; formattedWhen?: string };

export const priceTagState = state<PriceTagState>()({
  initial: { kind: "idle" },
  variants: [{ kind: "idle" }],
});

const transitions = {} satisfies Transitions<Props, PriceTagState>;

const render = ({ props }: RenderCtx<Props, PriceTagState>) => (
  <span class="price-tag" title={props.formattedWhen ?? "sempre"}>
    {props.label}: R$ {(props.amountCents / 100).toFixed(2).replace(".", ",")}
  </span>
);

export const PriceTag = defineComponent<Props, PriceTagState>({
  name: "price-tag",
  state: priceTagState,
  transitions,
  render,
});

export default PriceTag;
