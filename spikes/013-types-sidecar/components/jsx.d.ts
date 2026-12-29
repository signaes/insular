export {};
declare global {
  namespace JSX {
    interface Element {}
    interface IntrinsicElements {
      [elem: string]: Record<string, unknown>;
    }
    interface ElementChildrenAttribute {
      children: {};
    }
  }
}
