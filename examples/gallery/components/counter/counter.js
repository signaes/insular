import view from "./counter.view.js";
import { none, on } from "@insular/runtime";

export default {
  init: (props) => [{ count: props.count ?? 0 }, none()],

  update: (msg, model) => {
    if (msg.type === "increment") {
      return [{ ...model, count: model.count + 1 }, none()];
    }
    if (msg.type === "decrement") {
      return [{ ...model, count: model.count - 1 }, none()];
    }
    return [model, none()];
  },

  view,

  listen: () => [
    on("click", '[data-action="increment"]', () => ({ type: "increment" })),
    on("click", '[data-action="decrement"]', () => ({ type: "decrement" })),
  ],
};
