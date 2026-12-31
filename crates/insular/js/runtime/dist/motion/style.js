const TRANSFORM_KEYS = [
  "x",
  "y",
  "scale",
  "scaleX",
  "scaleY",
  "rotate"
];
export function isMotionObject(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
export function motionNumber(value) {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}
export function defaultMotionValue(key) {
  if (key === "opacity" || key === "scale" || key === "scaleX" || key === "scaleY") {
    return 1;
  }
  return 0;
}
export function motionTransform(values) {
  const parts = [];
  for (const key of TRANSFORM_KEYS) {
    const value = motionNumber(values[key]);
    if (value === null) {
      continue;
    }
    if (key === "x") {
      parts.push(`translateX(${String(value)}px)`);
    } else if (key === "y") {
      parts.push(`translateY(${String(value)}px)`);
    } else if (key === "scale") {
      parts.push(`scale(${String(value)})`);
    } else if (key === "scaleX") {
      parts.push(`scaleX(${String(value)})`);
    } else if (key === "scaleY") {
      parts.push(`scaleY(${String(value)})`);
    } else if (key === "rotate") {
      parts.push(`rotate(${String(value)}deg)`);
    }
  }
  return parts.length > 0 ? parts.join(" ") : null;
}
export function motionStyle(values) {
  const declarations = [];
  const opacity = motionNumber(values.opacity);
  if (opacity !== null) {
    declarations.push(`opacity:${String(opacity)}`);
  }
  const transform = motionTransform(values);
  if (transform !== null) {
    declarations.push(`transform:${transform}`);
  }
  return declarations.length > 0 ? declarations.join(";") : null;
}
export function applyMotionStyle(el, values) {
  const opacity = motionNumber(values.opacity);
  const transform = motionTransform(values);
  const style = el.style;
  if (style && typeof style === "object") {
    style.opacity = opacity === null ? "" : String(opacity);
    style.transform = transform ?? "";
    return;
  }
  const css = motionStyle(values);
  if (css === null) {
    el.removeAttribute("style");
  } else {
    el.setAttribute("style", css);
  }
}
export function resolveTarget(config, key) {
  const value = config[key];
  if (isMotionObject(value)) {
    return value;
  }
  if (typeof value === "string") {
    const variants = config.variants;
    if (!isMotionObject(variants)) {
      return null;
    }
    const target = variants[value];
    return isMotionObject(target) ? target : null;
  }
  if (Array.isArray(value)) {
    const variants = config.variants;
    const merged = {};
    let found = false;
    for (const item of value) {
      if (typeof item !== "string" || !isMotionObject(variants)) {
        continue;
      }
      const target = variants[item];
      if (isMotionObject(target)) {
        Object.assign(merged, target);
        found = true;
      }
    }
    return found ? merged : null;
  }
  return null;
}
export function mergeValues(base, extra) {
  return extra ? {
    ...base,
    ...extra
  } : { ...base };
}
export function parseMotionConfig(el) {
  const raw = el.getAttribute("data-insular-motion");
  if (raw === null) {
    return null;
  }
  try {
    const parsed = JSON.parse(raw);
    return isMotionObject(parsed) ? parsed : null;
  } catch {
    return null;
  }
}
export function prefersReducedMotion(doc) {
  return doc.defaultView?.matchMedia?.("(prefers-reduced-motion: reduce)").matches === true;
}
export function scheduleMotionFrame(callback) {
  if (typeof globalThis.requestAnimationFrame === "function") {
    const id = globalThis.requestAnimationFrame(() => callback());
    return () => {
      if (typeof globalThis.cancelAnimationFrame === "function") {
        globalThis.cancelAnimationFrame(id);
      }
    };
  }
  const id = setTimeout(callback, 16);
  return () => clearTimeout(id);
}
