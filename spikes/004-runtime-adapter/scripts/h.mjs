/** Shared h() -> HTML serializer for the build-time component runner. */
export function esc(value) {
  return String(value).replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}
export function attr(name, value) {
  if (value === undefined || value === null || value === false) return "";
  return ` ${name}="${esc(value)}"`;
}
export function h(tag, props, ...children) {
  if (typeof tag === "function") return tag(props || {});
  return { tag, props: props || {}, children: children.flat(Infinity) };
}
export function installH() {
  globalThis.h = h;
}
export function renderNode(node) {
  if (node === null || node === undefined || node === false || node === true) return "";
  if (typeof node === "string" || typeof node === "number") return esc(node);
  if (Array.isArray(node)) return node.map(renderNode).join("");
  const { tag, props, children } = node;
  let attrs = "";
  for (const [key, value] of Object.entries(props)) {
    if (key === "children") continue;
    if (key === "class") {
      const cls = Array.isArray(value) ? value.filter(Boolean).join(" ") : value;
      attrs += attr("class", cls);
    } else if (key === "salt" && value && typeof value === "object") {
      for (const [event, action] of Object.entries(value)) {
        const spec = typeof action === "string" ? { a: [action] } : { a: [action.click, action.arg || {}] };
        attrs += attr(`data-insular-salt-${event}`, JSON.stringify(spec));
      }
    } else if (key === "bridge" && value && typeof value === "object") {
      attrs += attr("data-insular-bridge-link", JSON.stringify(value));
    } else {
      attrs += attr(key, value);
    }
  }
  const inner = renderNode(children);
  if (tag === "input" || tag === "img" || tag === "br") return `<${tag}${attrs} />`;
  return `<${tag}${attrs}>${inner}</${tag}>`;
}
export function normalizeCore(html) {
  return html
    .replace(/\s+data-insular-[a-z-]+="[^"]*"/g, "")
    .replace(/>\s+</g, "><")
    .replace(/\s+/g, " ")
    .trim();
}
