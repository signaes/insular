"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.SidebarTreeItem = exports.treeItemState = void 0;
const runtime_1 = require("./runtime");
exports.treeItemState = (0, runtime_1.state)()({
    initial: { kind: "collapsed" },
    variants: [
        { kind: "collapsed" },
        { kind: "expanded", focusedLeaf: null },
        { kind: "expanded", focusedLeaf: 0 },
        { kind: "expanded", focusedLeaf: 2 },
    ],
});
const transitions = {
    toggle: ({ state }) => state.kind === "collapsed"
        ? { kind: "expanded", focusedLeaf: null }
        : { kind: "collapsed" },
    focusLeaf: ({ state, event }) => state.kind === "expanded"
        ? {
            kind: "expanded",
            focusedLeaf: Number(event.currentTarget.dataset.index),
        }
        : state,
    openDetails: ({ props }) => ({
        bridge: {
            target: "#admin-editor",
            swap: "innerHTML",
            history: "push",
            url: `/admin/catalogs/${props.catalogSlug}?product=${props.productSlug}&edit=details`,
        },
    }),
};
const render = ({ props, state }) => {
    const open = state.kind === "expanded";
    const focused = open ? state.focusedLeaf : null;
    return (h("li", { class: [
            "sidebar-tree-item",
            open && "sidebar-tree-item--open",
            !open && "sidebar-tree-item--closed",
        ] },
        h("div", { class: "sidebar-tree-row" },
            h("button", { type: "button", class: "sidebar-tree-toggle", "aria-expanded": open ? "true" : "false", salt: { click: "toggle" } },
                h("span", { class: "sidebar-tree-disc", "aria-hidden": "true" }, "\u203A"),
                h("span", { class: "sidebar-tree-label" }, "Caracter\u00EDsticas"))),
        h("div", { class: "sidebar-tree-collapse" },
            h("ul", { class: "sidebar-tree-children" }, props.lines.map((line, index) => (h("li", { class: "sidebar-tree-leaf" },
                h("a", { class: [
                        "sidebar-tree-leaf-link",
                        focused === index && "sidebar-tree-leaf-link--focus",
                    ], href: `/admin/catalogs/${props.catalogSlug}?product=${props.productSlug}&edit=details&focus=${index}`, bridge: { target: "#admin-editor", swap: "innerHTML", history: "push" }, salt: { click: "focusLeaf", arg: { index } } }, line))))))));
};
const name = "sidebar-tree-item";
exports.SidebarTreeItem = (0, runtime_1.defineComponent)({
    render,
    state: exports.treeItemState,
    transitions,
    name,
});
