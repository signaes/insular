import view from "./toggle.view.js";
import { none, on } from "@insular/runtime";

export default {
  init: (props) => [
    {
      label: props.label ?? "Toggle",
      pressed: props.pressed ?? false,
    },
    none(),
  ],

  update: (msg, model) => {
    if (msg.type === "toggle") {
      return [{ ...model, pressed: !model.pressed }, none()];
    }
    return [model, none()];
  },

  view,

  listen: () => [
    on("click", ".shadcn-toggle", () => ({ type: "toggle" })),
  ],
};
