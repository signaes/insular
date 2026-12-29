"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.state = state;
exports.defineComponent = defineComponent;
/** Declare a state union's initial value and matrix variants with compile-time coverage checks. */
function state() {
    return function spec(input) {
        if (!input.variants.some((variant) => JSON.stringify(variant) === JSON.stringify(input.initial))) {
            throw new Error("state.initial must be one of state.variants");
        }
        return input;
    };
}
/** Tie render, state spec, transitions and name into one component descriptor. */
function defineComponent(spec) {
    if (!spec.name.trim())
        throw new Error("defineComponent requires a non-empty name");
    return spec;
}
