import TypeTag from "./type-tag";
import Rule from "./rule.html";
import {
  defineComponent,
  state,
  type RenderCtx,
  type Transitions,
} from "./runtime";

// oxlint-disable-next-line no-unused-vars
declare const h: (tag: string, props: Record<string, unknown> | null, ...children: unknown[]) => unknown;

export type BadgeCardState = { kind: "idle" };
export type Props = { title: string };

export const badgeCardState = state<BadgeCardState>()({
  initial: { kind: "idle" },
  variants: [{ kind: "idle" }],
});

const transitions = {} satisfies Transitions<Props, BadgeCardState>;

const render = ({ props }: RenderCtx<Props, BadgeCardState>) => (
  <article class="badge-card">
    <h2 class="badge-card-title">{props.title}</h2>
    <TypeTag label="Novo" />
    <Rule tone="focus" />
  </article>
);

export const BadgeCard = defineComponent<Props, BadgeCardState>({
  name: "badge-card",
  state: badgeCardState,
  transitions,
  render,
});

export default BadgeCard;
