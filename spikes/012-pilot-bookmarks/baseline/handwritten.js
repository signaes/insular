// Handwritten baseline: vanilla event delegation over server markup, no component model.
(function () {
  const root = document.querySelector("[data-bookmark-manager]");
  const propsNode = document.getElementById("bookmark-props");
  if (!root || !propsNode) return;
  const props = JSON.parse(propsNode.textContent || "{}");
  let openTags = ["design"];
  let selectedTag = "design";
  let editing = null;
  let deleting = null;
  let saved = {};
  let deleted = [];
  function resolved(bookmark) { return saved[bookmark.id] ? { ...bookmark, ...saved[bookmark.id] } : bookmark; }
  function render() {
    const bookmarks = props.bookmarks.map(resolved).filter((b) => !deleted.includes(b.id));
    const visible = selectedTag ? bookmarks.filter((b) => b.tagId === selectedTag) : bookmarks;
    const tree = props.tags.map((tag) => {
      const open = openTags.includes(tag.id);
      const leaves = open ? bookmarks.filter((b) => b.tagId === tag.id).map((b) => `<li class="tag-tree-leaf">${b.label}</li>`).join("") : "";
      return `<li class="tag-tree-item"><div class="tag-tree-row"><button type="button" class="tag-tree-toggle" data-tag="${tag.id}" data-act="toggle">${open ? "▾" : "▸"}</button><button type="button" class="tag-tree-label${selectedTag === tag.id ? " tag-tree-label--selected" : ""}" data-tag="${tag.id}" data-act="select">${tag.label} <span class="tag-tree-count">${bookmarks.filter((b) => b.tagId === tag.id).length}</span></button></div>${open ? `<ul class="tag-tree-children">${leaves}</ul>` : ""}</li>`;
    }).join("");
    const rows = visible.map((b) => `<li class="bookmark-row" data-bookmark="${b.id}"><div class="bookmark-row-info"><a class="bookmark-link" href="${b.url}" target="_blank" rel="noreferrer">${b.label}</a><span class="bookmark-url">${b.url}</span></div><span class="bookmark-tag">${b.tagId}</span><div class="bookmark-row-actions"><button type="button" class="pill-button" data-id="${b.id}" data-act="edit">Editar</button><button type="button" class="pill-button pill-button--danger" data-id="${b.id}" data-act="remove">Remover</button></div></li>`).join("");
    const rail = editing ? `<section class="edit-panel"><h2 class="panel-title">Editar favorito</h2><label class="field"><span class="field-label">Rótulo</span><input class="field-input" data-field="label" value="${editing.label}"></label><label class="field"><span class="field-label">URL</span><input class="field-input" data-field="url" value="${editing.url}"></label>${editing.error ? `<p class="field-error">${editing.error}</p>` : ""}<div class="panel-actions"><button type="button" class="pill-button" data-act="cancel-edit">Cancelar</button><button type="button" class="pill-button pill-button--primary" data-act="save">Salvar</button></div></section>` : `<p class="rail-hint">Selecione um favorito e clique em Editar.</p>`;
    const modal = deleting ? `<div class="modal-backdrop"><section class="modal-card"><h2 class="modal-title">Remover favorito?</h2><p class="modal-body">“${deleting.label}” será removido da lista.</p><div class="modal-actions"><button type="button" class="pill-button" data-act="cancel-delete">Cancelar</button><button type="button" class="pill-button pill-button--danger" data-act="confirm-delete">Remover</button></div></section></div>` : "";
    root.innerHTML = `<div class="bookmark-app"><header class="bookmark-header"><div><h1 class="bookmark-title">${props.title}</h1><p class="bookmark-subtitle">${props.subtitle || ""}</p></div><span class="bookmark-count">${visible.length} links</span></header><div class="bookmark-layout"><aside class="tag-sidebar"><p class="tag-sidebar-heading">Tags</p><ul class="tag-tree">${tree}</ul></aside><section class="bookmark-main"><ul class="bookmark-list">${rows}</ul></section><aside class="bookmark-rail">${rail}</aside></div>${modal}</div>`;
  }
  root.addEventListener("click", (event) => {
    const el = event.target.closest("[data-act]");
    if (!el) return;
    const act = el.dataset.act;
    if (act === "toggle") openTags = openTags.includes(el.dataset.tag) ? openTags.filter((t) => t !== el.dataset.tag) : [...openTags, el.dataset.tag];
    if (act === "select") { selectedTag = el.dataset.tag; if (!openTags.includes(selectedTag)) openTags = [...openTags, selectedTag]; }
    if (act === "edit") { const b = props.bookmarks.find((x) => x.id === el.dataset.id); const r = resolved(b); editing = { id: b.id, label: r.label, url: r.url, error: null }; deleting = null; }
    if (act === "cancel-edit") editing = null;
    if (act === "save") { const label = editing.label.trim(); const url = editing.url.trim(); if (!label || !/^https?:\/\/\S+$/i.test(url)) editing.error = "Informe um rótulo e uma URL http(s)."; else { saved[editing.id] = { label, url }; editing = null; } }
    if (act === "remove") { const b = props.bookmarks.find((x) => x.id === el.dataset.id); deleting = resolved(b); }
    if (act === "cancel-delete") deleting = null;
    if (act === "confirm-delete") { deleted.push(deleting.id); deleting = null; }
    render();
  });
  root.addEventListener("input", (event) => {
    if (!editing) return;
    const field = event.target.dataset.field;
    if (field) editing[field] = event.target.value;
  });
  render();
})();
