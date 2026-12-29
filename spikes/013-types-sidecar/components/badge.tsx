import TypeTag from "./type-tag.html";

// oxlint-disable-next-line no-unused-vars
declare const h: (tag: string, props: Record<string, unknown> | null, ...children: unknown[]) => unknown;

export function Badge() {
  return (
    <div class="badge">
      <TypeTag label="Novo" tone="accent" />
    </div>
  );
}
