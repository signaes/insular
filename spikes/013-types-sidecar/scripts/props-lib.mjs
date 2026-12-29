// Shared metadata-based prop checks (fixtures and HTML templates) for spike 013.
export function literalValues(typeText) {
  const parts = typeText.split("|").map((part) => part.trim());
  if (parts.length === 0 || !parts.every((part) => /^"[^"]*"$/.test(part))) return null;
  return parts.map((part) => part.slice(1, -1));
}

export function validateValues(props, values, label) {
  const errors = [];
  for (const prop of props) {
    const present = Object.prototype.hasOwnProperty.call(values, prop.name);
    if (!present) {
      if (!prop.optional) errors.push(`${label}: missing required prop \`${prop.name}\` (${prop.type})`);
      continue;
    }
    const value = values[prop.name];
    const allowed = literalValues(prop.type);
    if (allowed && !allowed.includes(String(value))) {
      errors.push(`${label}: prop \`${prop.name}\` must be one of ${allowed.join(", ")}; got ${JSON.stringify(value)}`);
    }
    if (prop.type === "string" && typeof value !== "string") {
      errors.push(`${label}: prop \`${prop.name}\` must be a string`);
    }
    if (prop.type === "boolean" && typeof value !== "boolean") {
      errors.push(`${label}: prop \`${prop.name}\` must be a boolean`);
    }
  }
  const known = new Set(props.map((prop) => prop.name));
  for (const key of Object.keys(values)) {
    if (!known.has(key)) errors.push(`${label}: unknown prop \`${key}\``);
  }
  return errors;
}

export function extractTemplateProps(html, tagName) {
  const usages = [];
  const pattern = new RegExp(`<${tagName}\\b([^>]*)>`, "g");
  for (const match of html.matchAll(pattern)) {
    const attrsText = match[1];
    const values = {};
    const literalKinds = {};
    const attrPattern = /([:\w-]+)(?:\s*=\s*"([^"]*)")?/g;
    for (const attr of attrsText.matchAll(attrPattern)) {
      const name = attr[1];
      if (!name || name.startsWith(":")) continue;
      const raw = attr[2] ?? "";
      values[name] = raw;
      literalKinds[name] = !raw.includes("{{") && !raw.startsWith("{");
    }
    usages.push({ values, literalKinds });
  }
  return usages;
}
