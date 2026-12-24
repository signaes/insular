+++
id = "insular-0119"
title = "Escape the email document title before wrapping"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

HTML-05. crates/insular-email/src/boilerplate.rs:11-20: wrap interpolates the title directly into <title>{title}</title>; resolve_title can come from the title/subject prop (v.to_text()) or <title> node text, so a title containing </title> or markup injects raw HTML into the email document. Conforming: escape the title as text before insertion (or build the title node through mrk escaping) and keep body_html as the only rendered-HTML path. Verify with a test rendering props {title: "</title><script>x</script>"} and asserting escaped output; run cargo test -p insular-email.
