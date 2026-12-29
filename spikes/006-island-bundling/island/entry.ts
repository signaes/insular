import { rowClass, leafClass, formatPrice } from "./helpers";

export function toggleClasses(open: boolean) {
  return {
    className: rowClass(open),
    "aria-expanded": open ? "true" : "false",
  };
}

export function focusClass(index: number, focused: number | null): string {
  return leafClass(focused === index);
}

export function priceLabel(cents: number): string {
  return formatPrice(cents);
}
