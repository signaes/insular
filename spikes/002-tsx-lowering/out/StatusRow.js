"use strict";
// Illustrative proposal only: not wired into the insular compiler yet.
// Compiled at build time into Insular HTML + salt/bridge attributes (server render)
// and a small island runtime for local state transitions.
Object.defineProperty(exports, "__esModule", { value: true });
exports.StatusRow = exports.treeItemVariants = void 0;
const runtime_1 = require("./runtime");
exports.treeItemVariants = [
    { kind: "collapsed" },
    { kind: "expanded", focusedLeaf: null },
    { kind: "expanded", focusedLeaf: 0 },
    { kind: "expanded", focusedLeaf: 2 },
];
const _treeItemCovered = true;
const initial = { kind: "collapsed" };
const initialInVariants = exports.treeItemVariants.some((v) => v.kind === initial.kind);
const _initialCovered = true;
exports.StatusRow = (0, runtime_1.defineComponent)({
    name: "sidebar-tree-item",
    state: {
        initial,
        variants: exports.treeItemVariants,
    },
    transitions: {
        toggle: ({ state }) => state.kind === "collapsed"
            ? { kind: "expanded", focusedLeaf: null }
            : { kind: "collapsed" },
        focusLeaf: ({ state, event }) => {
            if (state.kind !== "expanded")
                return state;
            const index = Number(event.currentTarget.dataset.index);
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
        return (h("li", { class: ["sidebar-tree-item", open && "sidebar-tree-item--open", !open && "sidebar-tree-item--closed"] },
            h("div", { class: "sidebar-tree-row" },
                h("button", { type: "button", class: "sidebar-tree-toggle", "aria-expanded": open ? "true" : "false", salt: { click: "toggle" } },
                    h("span", { class: "sidebar-tree-disc", "aria-hidden": "true" }, "\u203A"),
                    h("span", { class: "sidebar-tree-label" }, "Caracter\u00EDsticas"))),
            h("div", { class: "sidebar-tree-collapse" },
                h("ul", { class: "sidebar-tree-children" }, props.lines.map((line, index) => (h("li", { class: "sidebar-tree-leaf" },
                    h("a", { class: ["sidebar-tree-leaf-link", focused === index && "sidebar-tree-leaf-link--focus"], href: `/admin/catalogs/${props.catalogSlug}?product=${props.productSlug}&edit=details&focus=${index}`, bridge: { target: "#admin-editor", swap: "innerHTML", history: "push" }, salt: { click: "focusLeaf", arg: { index } } }, line))))))));
    },
});
