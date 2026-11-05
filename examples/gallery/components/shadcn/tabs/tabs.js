import view from "./tabs.view.js";
import { none, on } from "@insular/runtime";

export default {
  init: (props) => [
    {
      tabs: props.tabs ?? [],
      active: props.tabs?.[0]?.id ?? null,
    },
    none(),
  ],

  update: (msg, model) => {
    if (msg.type === "select") {
      return [{ ...model, active: msg.id }, none()];
    }
    return [model, none()];
  },

  view,

  listen: () => [
    on("click", ".shadcn-tabs__trigger", (event) => ({
      type: "select",
      id: event.target.dataset.id,
    })),
  ],
};
