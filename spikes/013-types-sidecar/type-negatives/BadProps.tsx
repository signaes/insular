import TypeTag from "../components/type-tag.html";

// oxlint-disable-next-line no-unused-vars
declare const h: (tag: string, props: Record<string, unknown> | null, ...children: unknown[]) => unknown;

export function BadProps() {
  return <TypeTag label={123} tone="loud" />;
}
