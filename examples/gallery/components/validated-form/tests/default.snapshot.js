import {
  and,
  attrValue,
  coalesce,
  concat,
  equal,
  get,
  greater,
  greaterEqual,
  h,
  less,
  lessEqual,
  not,
  or,
  raw,
  text,
  toList,
  truthy,
} from "@insular/runtime";

export default function view(model, send) {
  return h("form", { class: "validated-form" }, [
      h("label", { class: "validated-form__field" }, [
          h("span", { class: "validated-form__label" }, "Name"),
          h("input", { class: "validated-form__input", type: "text", name: "name", value: attrValue(get(model, "name")), "data-field": "name", autocomplete: "off" }, []),
        ]),
      truthy(get(model, "errors.name")) ? h("p", { class: "validated-form__error" }, concat(get(model, "errors.name"))) : null,
      h("label", { class: "validated-form__field" }, [
          h("span", { class: "validated-form__label" }, "Email"),
          h("input", { class: "validated-form__input", type: "email", name: "email", value: attrValue(get(model, "email")), "data-field": "email", autocomplete: "off" }, []),
        ]),
      truthy(get(model, "errors.email")) ? h("p", { class: "validated-form__error" }, concat(get(model, "errors.email"))) : null,
      h("label", { class: "validated-form__field" }, [
          h("span", { class: "validated-form__label" }, "Password"),
          h("input", { class: "validated-form__input", name: "password", type: "password", value: attrValue(get(model, "password")), "data-field": "password", autocomplete: "new-password" }, []),
        ]),
      truthy(get(model, "errors.password")) ? h("p", { class: "validated-form__error" }, concat(get(model, "errors.password"))) : null,
      truthy(get(model, "valid")) ? h("button", { class: "validated-form__submit", type: "submit" }, "Submit")
          : h("button", { class: "validated-form__submit", type: "submit", disabled: true }, "Submit")
    ]);
}
