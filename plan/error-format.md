## Appendix B — Error message format


`insular check` and `insular build`:

```
error: pages/card.html:12:9: unknown directive `:nope`
   |
12 |   <div :nope="x">…</div>
   |          ^^^^
   |
   = hint: directives are `:each`, `:if`, `:else-if`, `:else`, `:html`, `:island`
```

- The `file:line:col` is relative to the site root and always present.
- Column numbers are 1-based and count characters, not bytes.
- Hints are optional; the message is mandatory.
- `insular check` prints every diagnostic and exits `1`; a clean tree exits `0`.
- In 0.2 the macro emits the same body prefixed with `insular: ` at the macro call site, because stable Rust cannot point a span into the `.html` file.

---

