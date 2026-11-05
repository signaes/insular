import view from "./accordion.view.js";
import { none, on } from "@insular/runtime";

export default {
  init: (props) => [
    {
      items: props.items ?? [],
      open: props.items?.[0]?.id ?? null,
    },
    none(),
  ],

  update: (msg, model) => {
    if (msg.type === "toggle") {
      return [
        { ...model, open: model.open === msg.id ? null : msg.id },
        none(),
      ];
    }
    return [model, none()];
  },

  view,

  listen: () => [
    on("click", ".shadcn-accordion__trigger", (event) => ({
      type: "toggle",
      id: event.target.dataset.id,
    })),
  ],
};
