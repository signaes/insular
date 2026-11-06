/**
* Return `true` when `value` is a scope target object.
*/
export function isScopeTarget(value) {
  return typeof value === "object" && value !== null && "_salt_scope" in value && typeof value._salt_scope.kind === "string";
}
