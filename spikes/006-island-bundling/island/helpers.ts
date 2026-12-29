import clsx from "clsx";

export function rowClass(open: boolean): string {
  return clsx("sidebar-tree-item", {
    "sidebar-tree-item--open": open,
    "sidebar-tree-item--closed": !open,
  });
}

export function leafClass(focused: boolean): string {
  return clsx("sidebar-tree-leaf-link", {
    "sidebar-tree-leaf-link--focus": focused,
  });
}

export function formatPrice(cents: number): string {
  return `R$ ${(cents / 100).toFixed(2).replace(".", ",")}`;
}

export function unusedHelper(): string {
  return "TREE_SHAKE_ME_SHOULD_NOT_BE_BUNDLED";
}
