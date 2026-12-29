import clsx from "clsx";
import {
  defineComponent,
  state,
  type RenderCtx,
  type Transitions,
} from "./runtime";

// oxlint-disable-next-line no-unused-vars
declare const h: (tag: string, props: Record<string, unknown> | null, ...children: unknown[]) => unknown;

export type TreeItemState =
  | { kind: "collapsed" }
  | { kind: "expanded"; focusedLeaf: number | null };

export type Props = {
  catalogSlug: string;
  productSlug: string;
  label: string;
  lines: string[];
};

export const treeItemState = state<TreeItemState>()({
  initial: { kind: "collapsed" },
  variants: [
    { kind: "collapsed" },
    { kind: "expanded", focusedLeaf: null },
    { kind: "expanded", focusedLeaf: 0 },
    { kind: "expanded", focusedLeaf: 2 },
  ],
});

const transitions = {
  toggle: ({ state }: { state: TreeItemState }) =>
    state.kind === "collapsed"
      ? { kind: "expanded", focusedLeaf: null }
      : { kind: "collapsed" },

  focusLeaf: ({ state, event }: { state: TreeItemState; event: Event }) =>
    state.kind === "expanded"
      ? {
          kind: "expanded",
          focusedLeaf: Number((event.currentTarget as HTMLElement).dataset.index),
        }
      : state,

  openDetails: ({ props }: { props: Props }) => ({
    bridge: {
      target: "#admin-editor",
      swap: "innerHTML",
      history: "push",
      url: `/admin/catalogs/${props.catalogSlug}?product=${props.productSlug}&edit=details`,
    },
  }),
} satisfies Transitions<Props, TreeItemState>;

const render = ({ props, state }: RenderCtx<Props, TreeItemState>) => {
  const open = state.kind === "expanded";
  const focused = open ? state.focusedLeaf : null;

  return (
    <li
      class={clsx("sidebar-tree-item", {
        "sidebar-tree-item--open": open,
        "sidebar-tree-item--closed": !open,
      })}
    >
      <div class="sidebar-tree-row">
        <button
          type="button"
          class="sidebar-tree-toggle"
          aria-expanded={open ? "true" : "false"}
          salt={{ click: "toggle" }}
        >
          <span class="sidebar-tree-disc" aria-hidden="true">›</span>
          <span class="sidebar-tree-label">Características</span>
        </button>
      </div>
      <div class="sidebar-tree-collapse">
        <ul class="sidebar-tree-children">
          {props.lines.map((line, index) => (
            <li class="sidebar-tree-leaf">
              <a
                class={clsx("sidebar-tree-leaf-link", {
                  "sidebar-tree-leaf-link--focus": focused === index,
                })}
                href={`/admin/catalogs/${props.catalogSlug}?product=${props.productSlug}&edit=details&focus=${index}`}
                bridge={{ target: "#admin-editor", swap: "innerHTML", history: "push" }}
                salt={{ click: "focusLeaf", arg: { index } }}
              >
                {line}
              </a>
            </li>
          ))}
        </ul>
      </div>
    </li>
  );
};

const name = "sidebar-tree-item";

export const SidebarTreeItem = defineComponent<Props, TreeItemState>({
  render,
  state: treeItemState,
  transitions,
  name,
});
