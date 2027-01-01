/**
 * Tests for salt action argument parsing helpers.
 *
 * @module
 */

import { assert, assertEquals } from "../../runtime/tests/assert.ts";
import {
  isScopeTarget,
  logActionError,
  readNonEmptyStringArg,
  readOptionalStringArg,
  readOptionalTargetArg,
  readRequiredTargetArg,
  readStringArg,
} from "../src/core.ts";

test.each([
  {
    name: "scope target with kind",
    value: { _salt_scope: { kind: "parent" } },
    expected: true,
  },
  {
    name: "scope target with selector",
    value: { _salt_scope: { kind: "closest", selector: ".item" } },
    expected: true,
  },
  { name: "null", value: null, expected: false },
  { name: "array", value: [], expected: false },
  { name: "string", value: "_salt_scope", expected: false },
  { name: "number", value: 1, expected: false },
  { name: "object without scope", value: {}, expected: false },
  { name: "null scope", value: { _salt_scope: null }, expected: false },
  { name: "string scope", value: { _salt_scope: "parent" }, expected: false },
  {
    name: "non-string kind",
    value: { _salt_scope: { kind: 1 } },
    expected: false,
  },
])("isScopeTarget handles $name", ({ value, expected }) => {
  assertEquals(isScopeTarget(value), expected);
});

type StringArgCase = {
  name: string;
  args: unknown[];
  index: number;
  expected?: string;
  errorEquals?: string;
};

const stringArgCases: StringArgCase[] = [
  { name: "string", args: ["value"], index: 0, expected: "value" },
  { name: "empty string", args: [""], index: 0, expected: "" },
  { name: "missing index", args: [], index: 0, errorEquals: "missing name" },
  {
    name: "undefined value",
    args: [undefined],
    index: 0,
    errorEquals: "missing name",
  },
  {
    name: "number",
    args: [42],
    index: 0,
    errorEquals: "bad name: expected a string, got number",
  },
  {
    name: "null",
    args: [null],
    index: 0,
    errorEquals: "bad name: expected a string, got null",
  },
  {
    name: "array",
    args: [["x"]],
    index: 0,
    errorEquals: "bad name: expected a string, got array",
  },
  {
    name: "object",
    args: [{}],
    index: 0,
    errorEquals: "bad name: expected a string, got object",
  },
  {
    name: "boolean",
    args: [false],
    index: 0,
    errorEquals: "bad name: expected a string, got boolean",
  },
];

test.each(stringArgCases)("readStringArg handles $name", (testCase) => {
  const errors: string[] = [];
  const result = readStringArg(testCase.args, testCase.index, "name", errors);

  assertEquals(result, testCase.expected, testCase.name);

  if (testCase.errorEquals !== undefined) {
    assertEquals(errors, [testCase.errorEquals], testCase.name);
    return;
  }

  assertEquals(errors, [], testCase.name);
});

test.each([
  {
    name: "non-empty string",
    args: ["value"],
    expected: "value",
    errors: [],
  },
  {
    name: "empty string",
    args: [""],
    expected: undefined,
    errors: ["bad name: expected a non-empty string"],
  },
  {
    name: "missing",
    args: [],
    expected: undefined,
    errors: ["missing name"],
  },
  {
    name: "wrong type",
    args: [1],
    expected: undefined,
    errors: ["bad name: expected a string, got number"],
  },
])(
  "readNonEmptyStringArg handles $name",
  ({ name, args, expected, errors }) => {
    const actualErrors: string[] = [];
    const result = readNonEmptyStringArg(args, 0, "name", actualErrors);

    assertEquals(result, expected, name);
    assertEquals(actualErrors, errors, name);
  },
);

test.each([
  {
    name: "missing",
    args: [],
    expected: undefined,
    errors: [],
  },
  {
    name: "undefined",
    args: [undefined],
    expected: undefined,
    errors: [],
  },
  {
    name: "string",
    args: ["value"],
    expected: "value",
    errors: [],
  },
  {
    name: "empty string",
    args: [""],
    expected: "",
    errors: [],
  },
  {
    name: "wrong type",
    args: [false],
    expected: undefined,
    errors: ["bad name: expected a string, got boolean"],
  },
])(
  "readOptionalStringArg handles $name",
  ({ name, args, expected, errors }) => {
    const actualErrors: string[] = [];
    const result = readOptionalStringArg(args, 0, "name", actualErrors);

    assertEquals(result, expected, name);
    assertEquals(actualErrors, errors, name);
  },
);

test.each([
  { name: "missing", args: [], errorEquals: "missing target" },
  { name: "undefined", args: [undefined], expected: undefined },
  { name: "string", args: ["#panel"], expected: "#panel" },
  { name: "string array", args: [["#a", "#b"]], expected: ["#a", "#b"] },
  {
    name: "scope target",
    args: [{ _salt_scope: { kind: "closest", selector: ".item" } }],
    expected: { _salt_scope: { kind: "closest", selector: ".item" } },
  },
  {
    name: "number",
    args: [42],
    errorEquals:
      "bad target: target selector must be a string, an array of strings, or a scope target",
  },
  {
    name: "null",
    args: [null],
    errorEquals:
      "bad target: target selector must be a string, an array of strings, or a scope target",
  },
  {
    name: "mixed array",
    args: [["#panel", 42]],
    errorEquals:
      "bad target: target selector must be a string, an array of strings, or a scope target",
  },
  {
    name: "plain object",
    args: [{}],
    errorEquals:
      "bad target: target selector must be a string, an array of strings, or a scope target",
  },
])(
  "readRequiredTargetArg handles $name",
  ({ name, args, expected, errorEquals }) => {
    const errors: string[] = [];
    const result = readRequiredTargetArg(args, 0, "target", errors);

    assertEquals(result, expected, name);
    assertEquals(errors, errorEquals === undefined ? [] : [errorEquals], name);
  },
);

test.each([
  { name: "missing", args: [], expected: undefined, errors: [] },
  { name: "undefined", args: [undefined], expected: undefined, errors: [] },
  { name: "string", args: ["#panel"], expected: "#panel", errors: [] },
  { name: "string array", args: [["#a"]], expected: ["#a"], errors: [] },
  {
    name: "scope target",
    args: [{ _salt_scope: { kind: "parent" } }],
    expected: { _salt_scope: { kind: "parent" } },
    errors: [],
  },
  {
    name: "wrong type",
    args: [42],
    expected: undefined,
    errors: [
      "bad target: target selector must be a string, an array of strings, or a scope target",
    ],
  },
])(
  "readOptionalTargetArg handles $name",
  ({ name, args, expected, errors }) => {
    const actualErrors: string[] = [];
    const result = readOptionalTargetArg(args, 0, "target", actualErrors);

    assertEquals(result, expected, name);
    assertEquals(actualErrors, errors, name);
  },
);

test("logActionError logs the action and every error", () => {
  const errors: string[] = [];
  const original = console.error;

  console.error = (...args: unknown[]) => {
    errors.push(args.map(String).join(" "));
  };

  try {
    logActionError("toggle", ["missing target", "bad className"]);
  } finally {
    console.error = original;
  }

  assertEquals(errors, ["insular: toggle: missing target; bad className"]);
  assert(errors[0].includes("toggle"), errors[0]);
});
