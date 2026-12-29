import {
  defineComponent,
  state,
  type RenderCtx,
  type Transitions,
} from "./runtime";

// oxlint-disable-next-line no-unused-vars
declare const h: (tag: string, props: Record<string, unknown> | null, ...children: unknown[]) => unknown;

export type Tag = { id: string; label: string };
export type Bookmark = { id: string; label: string; url: string; tagId: string };
export type SavedBookmark = { label: string; url: string };

export type Props = {
  title: string;
  subtitle?: string;
  tags: Tag[];
  bookmarks: Bookmark[];
};

type BaseFields = {
  openTags: string[];
  selectedTag: string | null;
  saved: Record<string, SavedBookmark>;
  deleted: string[];
};

export type ManagerState =
  | ({ kind: "idle" } & BaseFields)
  | ({
      kind: "editing";
      editingId: string;
      draftLabel: string;
      draftUrl: string;
      error: string | null;
    } & BaseFields)
  | ({ kind: "deleting"; confirmId: string } & BaseFields);

const base: BaseFields = {
  openTags: ["design"],
  selectedTag: "design",
  saved: {},
  deleted: [],
};

export const managerState = state<ManagerState>()({
  initial: { kind: "idle", ...base },
  variants: [
    { kind: "idle", ...base },
    {
      kind: "editing",
      ...base,
      editingId: "b1",
      draftLabel: "Figma",
      draftUrl: "not-a-url",
      error: null,
    },
    {
      kind: "editing",
      ...base,
      editingId: "b1",
      draftLabel: "",
      draftUrl: "ftp://example.com",
      error: "Informe um rótulo e uma URL http(s).",
    },
    { kind: "deleting", ...base, confirmId: "b1" },
  ],
});

function baseFields(current: ManagerState): BaseFields {
  return {
    openTags: current.openTags,
    selectedTag: current.selectedTag,
    saved: current.saved,
    deleted: current.deleted,
  };
}

function toIdle(current: ManagerState): BaseFields {
  return baseFields(current);
}

function resolved(prefs: SavedBookmark | undefined, bookmark: Bookmark): Bookmark {
  return prefs ? { ...bookmark, label: prefs.label, url: prefs.url } : bookmark;
}

const transitions = {
  toggleTag: ({ state, event }: { state: ManagerState; event: Event }) => {
    const tag = (event.currentTarget as HTMLElement).dataset.tag;
    if (!tag) return state;
    const open = state.openTags.includes(tag)
      ? state.openTags.filter((entry) => entry !== tag)
      : [...state.openTags, tag];
    return { ...state, openTags: open };
  },

  selectTag: ({ state, event }: { state: ManagerState; event: Event }) => {
    const tag = (event.currentTarget as HTMLElement).dataset.tag ?? null;
    const open = tag && !state.openTags.includes(tag) ? [...state.openTags, tag] : state.openTags;
    return { kind: "idle", ...toIdle(state), selectedTag: tag, openTags: open };
  },

  startEdit: ({ state, props, event }: { state: ManagerState; props: Props; event: Event }) => {
    const id = (event.currentTarget as HTMLElement).dataset.id;
    const bookmark = props.bookmarks.find((entry) => entry.id === id);
    if (!bookmark) return state;
    const current = resolved(state.saved[bookmark.id], bookmark);
    return {
      kind: "editing",
      ...baseFields(state),
      editingId: bookmark.id,
      draftLabel: current.label,
      draftUrl: current.url,
      error: null,
    };
  },

  editLabel: ({ state, event }: { state: ManagerState; event: Event }) => {
    if (state.kind !== "editing") return state;
    return { ...state, draftLabel: (event.target as HTMLInputElement).value, error: null };
  },

  editUrl: ({ state, event }: { state: ManagerState; event: Event }) => {
    if (state.kind !== "editing") return state;
    return { ...state, draftUrl: (event.target as HTMLInputElement).value, error: null };
  },

  saveEdit: ({ state }: { state: ManagerState }) => {
    if (state.kind !== "editing") return state;
    const label = state.draftLabel.trim();
    const url = state.draftUrl.trim();
    const error =
      !label || !/^https?:\/\/\S+$/i.test(url)
        ? "Informe um rótulo e uma URL http(s)."
        : null;
    if (error) return { ...state, error };
    const saved = {
      ...state.saved,
      [state.editingId]: { label, url },
    };
    return { kind: "idle", ...baseFields(state), saved };
  },

  cancelEdit: ({ state }: { state: ManagerState }) => {
    if (state.kind !== "editing") return state;
    return { kind: "idle", ...baseFields(state) };
  },

  requestDelete: ({ state, event }: { state: ManagerState; event: Event }) => {
    const id = (event.currentTarget as HTMLElement).dataset.id;
    if (!id) return state;
    return { kind: "deleting", ...toIdle(state), confirmId: id };
  },

  cancelDelete: ({ state }: { state: ManagerState }) => {
    if (state.kind !== "deleting") return state;
    return { kind: "idle", ...baseFields(state) };
  },

  confirmDelete: ({ state }: { state: ManagerState }) => {
    if (state.kind !== "deleting") return state;
    return {
      kind: "idle",
      ...baseFields(state),
      deleted: [...state.deleted, state.confirmId],
    };
  },
} satisfies Transitions<Props, ManagerState>;

const render = ({ props, state }: RenderCtx<Props, ManagerState>) => {
  const bookmarks = props.bookmarks
    .map((entry) => resolved(state.saved[entry.id], entry))
    .filter((entry) => !state.deleted.includes(entry.id));
  const visible = state.selectedTag
    ? bookmarks.filter((entry) => entry.tagId === state.selectedTag)
    : bookmarks;
  const deletingBookmark =
    state.kind === "deleting"
      ? bookmarks.find((entry) => entry.id === state.confirmId) ?? null
      : null;

  return (
    <div class="bookmark-app">
      <header class="bookmark-header">
        <div>
          <h1 class="bookmark-title">{props.title}</h1>
          {props.subtitle ? <p class="bookmark-subtitle">{props.subtitle}</p> : null}
        </div>
        <span class="bookmark-count">{visible.length} links</span>
      </header>
      <div class="bookmark-layout">
        <aside class="tag-sidebar" aria-label="Tags">
          <p class="tag-sidebar-heading">Tags</p>
          <ul class="tag-tree">
            {props.tags.map((tag) => {
              const isOpen = state.openTags.includes(tag.id);
              const isSelected = state.selectedTag === tag.id;
              const count = bookmarks.filter((entry) => entry.tagId === tag.id).length;
              return (
                <li class={["tag-tree-item", isOpen && "tag-tree-item--open"]}>
                  <div class="tag-tree-row">
                    <button
                      type="button"
                      class="tag-tree-toggle"
                      aria-expanded={isOpen ? "true" : "false"}
                      aria-label={`Alternar ${tag.label}`}
                      data-tag={tag.id}
                      salt={{ click: "toggleTag" }}
                    >
                      {isOpen ? "▾" : "▸"}
                    </button>
                    <button
                      type="button"
                      class={["tag-tree-label", isSelected && "tag-tree-label--selected"]}
                      data-tag={tag.id}
                      salt={{ click: "selectTag" }}
                    >
                      {tag.label} <span class="tag-tree-count">{count}</span>
                    </button>
                  </div>
                  {isOpen ? (
                    <ul class="tag-tree-children">
                      {bookmarks
                        .filter((entry) => entry.tagId === tag.id)
                        .map((entry) => (
                          <li class="tag-tree-leaf">{entry.label}</li>
                        ))}
                    </ul>
                  ) : null}
                </li>
              );
            })}
          </ul>
        </aside>
        <section class="bookmark-main" aria-label="Favoritos">
          <ul class="bookmark-list">
            {visible.map((bookmark) => (
              <li class="bookmark-row" data-bookmark={bookmark.id}>
                <div class="bookmark-row-info">
                  <a class="bookmark-link" href={bookmark.url} target="_blank" rel="noreferrer">{bookmark.label}</a>
                  <span class="bookmark-url">{bookmark.url}</span>
                </div>
                <span class="bookmark-tag">{props.tags.find((tag) => tag.id === bookmark.tagId)?.label ?? bookmark.tagId}</span>
                <div class="bookmark-row-actions">
                  <button
                    type="button"
                    class="pill-button"
                    data-id={bookmark.id}
                    salt={{ click: "startEdit" }}
                  >Editar</button>
                  <button
                    type="button"
                    class="pill-button pill-button--danger"
                    data-id={bookmark.id}
                    salt={{ click: "requestDelete" }}
                  >Remover</button>
                </div>
              </li>
            ))}
          </ul>
        </section>
        <aside class="bookmark-rail">
          {state.kind === "editing" ? (
            <section class="edit-panel" aria-label="Editar favorito">
              <h2 class="panel-title">Editar favorito</h2>
              <label class="field">
                <span class="field-label">Rótulo</span>
                <input
                  class="field-input"
                  type="text"
                  value={state.draftLabel}
                  data-field="label"
                  salt={{ input: "editLabel" }}
                />
              </label>
              <label class="field">
                <span class="field-label">URL</span>
                <input
                  class="field-input"
                  type="text"
                  value={state.draftUrl}
                  data-field="url"
                  salt={{ input: "editUrl" }}
                />
              </label>
              {state.error ? <p class="field-error" role="alert">{state.error}</p> : null}
              <div class="panel-actions">
                <button type="button" class="pill-button" salt={{ click: "cancelEdit" }}>Cancelar</button>
                <button type="button" class="pill-button pill-button--primary" salt={{ click: "saveEdit" }}>Salvar</button>
              </div>
            </section>
          ) : (
            <p class="rail-hint">Selecione um favorito e clique em Editar.</p>
          )}
        </aside>
      </div>
      {state.kind === "deleting" && deletingBookmark ? (
        <div class="modal-backdrop" role="presentation">
          <section class="modal-card" role="dialog" aria-modal="true" aria-labelledby="delete-title">
            <h2 id="delete-title" class="modal-title">Remover favorito?</h2>
            <p class="modal-body">“{deletingBookmark.label}” será removido da lista.</p>
            <div class="modal-actions">
              <button type="button" class="pill-button" salt={{ click: "cancelDelete" }}>Cancelar</button>
              <button type="button" class="pill-button pill-button--danger" salt={{ click: "confirmDelete" }}>Remover</button>
            </div>
          </section>
        </div>
      ) : null}
    </div>
  );
};

export const BookmarkManager = defineComponent<Props, ManagerState>({
  name: "bookmark-manager",
  state: managerState,
  transitions,
  render,
});

export default BookmarkManager;
