import { on } from "@insular/runtime";
import view from "./counter.view.js";

function init(props) {
  return [{ count: props.count ?? 0 }, { tag: "none" }];
}

function update(msg, model) {
  if (msg.tag === "inc") {
    return [{ count: model.count + 1 }, { tag: "none" }];
  }
  return [model, { tag: "none" }];
}

function listen() {
  return [on("click", ".inc", () => ({ tag: "inc" }))];
}

export default { init, update, view, listen };
