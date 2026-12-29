// Illustrative proposal only: not wired into the insular compiler yet.
// Compiled at build time into Insular HTML + salt/bridge attributes (server render)
// and a small island runtime for local state transitions.

import { defineComponent } from "./runtime";

// oxlint-disable-next-line no-unused-vars
declare const h: (tag: string, props: Record<string, unknown> | null, ...children: unknown[]) => unknown;

export type TreeItemState =
  | { kind: "collapsed" }
  | { kind: "expanded"; focusedLeaf: number | null };

export const treeItemVariants = [
  { kind: "collapsed" },
  { kind: "expanded", focusedLeaf: null },
  { kind: "expanded", focusedLeaf: 0 },
  { kind: "expanded", focusedLeaf: 2 },
] as const satisfies readonly TreeItemState[];

// Compile error when a variant kind has no matrix entry.
type MissingTreeItemKind = Exclude<
  TreeItemState["kind"],
  (typeof treeItemVariants)[number]["kind"]
>;
const _treeItemCovered: MissingTreeItemKind extends never ? true : never = true;

export type Props = {
  catalogSlug: string;
  productSlug: string;
  label: string;
  lines: string[];
};

const initial: TreeItemState = { kind: "collapsed" };
const initialInVariants = treeItemVariants.some((v) => v.kind === initial.kind);
const _initialCovered: true extends typeof initialInVariants ? true : never = true;

export const StatusRow = defineComponent<Props, TreeItemState>({
  name: "sidebar-tree-item",
  state: {
    initial,
    variants: treeItemVariants,
  },

  transitions: {
    toggle: ({ state }) =>
      state.kind === "collapsed"
        ? { kind: "expanded", focusedLeaf: null }
        : { kind: "collapsed" },

    focusLeaf: ({ state, event }) => {
      if (state.kind !== "expanded") return state;
      const index = Number((event.currentTarget as HTMLElement).dataset.index);
      return { kind: "expanded", focusedLeaf: index };
    },

    openDetails: ({ props }) => ({
      bridge: {
        target: "#admin-editor",
        swap: "innerHTML",
        history: "push",
        url: `/admin/catalogs/${props.catalogSlug}?product=${props.productSlug}&edit=details`,
      },
    }),
  },

  render({ props, state }) {
    const open = state.kind === "expanded";
    const focused = open ? state.focusedLeaf : null;
    return (
      <li class={["sidebar-tree-item", open && "sidebar-tree-item--open", !open && "sidebar-tree-item--closed"]}>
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
                  class={["sidebar-tree-leaf-link", focused === index && "sidebar-tree-leaf-link--focus"]}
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
  },
});
