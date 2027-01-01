+++
id = "insular-0119"
title = "Escape the email document title before wrapping"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

HTML-05. crates/insular-email/src/boilerplate.rs:11-20: wrap interpolates the title directly into <title>{title}</title>; resolve_title can come from the title/subject prop (v.to_text()) or <title> node text, so a title containing </title> or markup injects raw HTML into the email document. Conforming: escape the title as text before insertion (or build the title node through mrk escaping) and keep body_html as the only rendered-HTML path. Verify with a test rendering props {title: "</title><script>x</script>"} and asserting escaped output; run cargo test -p insular-email.

## Done evidence

Escape resolved email title as text in boilerplate; tests and docs updated; full gate green

- **Implementation:** `crates/insular-email/src/boilerplate.rs` escapes the resolved title through `insular::render_nodes(&[Node::Text(title.to_string().into())])` (mrk text escaping: `&`, `<`, `>`, `"`) before wrapping it in `<title>`; `body_html` remains the only raw HTML path.
- **Tests:** `boilerplate::tests::wrap_escapes_title_as_text` verifies `</title><script>x</script> & "raw"` renders escaped; `template::tests::escapes_title_prop_text` renders props `{"title":"</title><script>x</script>"}` and asserts escaped output with no raw `<script>` or `</title><script>`. Existing 36 email tests and doc-test pass (`cargo test -p insular-email`).
- **Docs:** `crates/insular-cli/docs/email.md` boilerplate section documents that the resolved title is escaped as text and the body is the only raw HTML path.
- **Gate:** `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exited 0 (fmt, clippy workspace/server, workspace/server tests, docs, machete, audit, coverage line/function 100% for insular-email, CLI builds/checks, JS runtime/salt/e2e checks, example site and scaffold smoke).
