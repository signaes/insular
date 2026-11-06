import view from "./scope-island.view.js";
import { none } from "@insular/runtime";

export default {
  init: () => [{}, none()],

  update: (msg, model) => [model, none()],

  view,
};
