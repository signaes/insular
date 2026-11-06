import view from "./validated-form.view.js";
import { none, on } from "@insular/runtime";

function validateField(field, value) {
  const trimmed = value?.trim() ?? "";

  if (field === "name") {
    if (trimmed.length < 2) {
      return "Name must be at least 2 characters.";
    }
  }

  if (field === "email") {
    if (!trimmed.includes("@")) {
      return "Please enter a valid email address.";
    }
  }

  if (field === "password") {
    if (value.length < 8) {
      return "Password must be at least 8 characters.";
    }
  }

  return null;
}

function validate(model) {
  const errors = {};

  for (const field of model.touched) {
    const error = validateField(field, model[field]);
    if (error) {
      errors[field] = error;
    }
  }

  return { errors, valid: model.touched.length === 3 && Object.keys(errors).length === 0 };
}

function withValidation(model) {
  const { errors, valid } = validate(model);
  return { ...model, errors, valid };
}

export default {
  init: (props) => {
    const model = {
      name: props.name ?? "",
      email: props.email ?? "",
      password: props.password ?? "",
      touched: [],
      errors: {},
      valid: false,
    };
    return [withValidation(model), none()];
  },

  update: (msg, model) => {
    if (msg.type === "update") {
      const touched = model.touched.includes(msg.field)
        ? model.touched
        : [...model.touched, msg.field];
      return [withValidation({ ...model, [msg.field]: msg.value, touched }), none()];
    }
    if (msg.type === "submit") {
      return [withValidation({ ...model, touched: ["name", "email", "password"] }), none()];
    }
    return [model, none()];
  },

  view,

  listen: () => [
    on("input", "[data-field]", (event) => ({
      type: "update",
      field: event.target.dataset.field,
      value: event.target.value,
    })),
    on("submit", "form", (event) => {
      event.preventDefault();
      return { type: "submit" };
    }),
  ],
};
