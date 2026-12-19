export default {
  init(props, root) {
    const count = Number(root.getAttribute("data-init-count") ?? "0") + 1;
    root.setAttribute("data-init-count", String(count));
    return [{ props }, { tag: "none" }];
  },
  update(_msg, model) {
    return [model, { tag: "none" }];
  },
  view(model) {
    return { kind: "text", value: JSON.stringify(model.props) };
  },
};
