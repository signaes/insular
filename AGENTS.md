# AGENTS.md — working agreement

`insular` is an HTML component library for Rust. It ships a static-site
generator over `.html` pages, layouts, and components, plus typed Rust builders
(`insular-macros`) that render the same components from a Rust backend.
`PLAN.md` is the specification and the only source of truth. Read it end to end
before writing code.

## Start here

1. Read `PLAN.md`. Sections 11 (decisions log) and 12 (confirmed decision
   ledger) are contractual.
2. Load the `coding-styleguide` skill. Load `rust` for language work.
3. Check the current milestone in `PLAN.md` §10 and `git log`. Right now that is
   **M24 planned** — modularize large source files. M0 through M23 are done:
   the workspace, CLI, gallery, component lifecycle, git-backed components,
   email crate, and both static-site and backend view rendering are implemented.
4. Restate the target ticket's acceptance criteria from `PLAN.md` §9 as failing
   tests before implementing. Site tickets use §9.8.

## Working rules

- **Do not re-litigate decisions silently.** If reality forces a change, append
  a row to `PLAN.md` §11 with the date and reason.
- **Do not stall on new decisions.** Pick a default, append it to §11 with the
  date and reason, and continue.
- **Do not expand scope.** Ideas that are good but out of scope go to §18.
- **Keep the tree green.** Run the commands below before handing off.
- **Write the test first.** Every behavior in §9 is an executable acceptance
  criterion.
- **Update `PLAN.md`.** Mark tickets done, record divergences, and keep the
  resume checklist accurate.

## Release tags

- **Never delete or move an existing Git release tag.** If a tag is wrong, cut a
  new release with the next version rather than rewriting history. Tags are
  append-only so that installed binaries, lock files, and external references
  remain reproducible.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
cargo machete
insular check examples/site
```

The workspace and CLI are implemented. Run the full set. If `examples/site` is
not present or not relevant, validate with `insular check .` on a scratch site.

## Rust rules

These are the project's Rust rules. They are mandatory unless a rule is marked
as not applicable below.

### Compilation and lint

- Code must compile without any warnings.
- Code must be clear of any Clippy warnings.
- `cargo machete` must not find any unused dependencies.
- `cargo fmt --check` must confirm file formatting.

### Documentation

- All functions and types must have RustDoc comments. Compile with
  `#![deny(missing_docs)]` (stricter than the source rule's `#[warn(...)]`,
  matching `PLAN.md` §14).
- All modules MUST have a RustDoc header describing what they do.

### Structure

- Prefer `lib.rs` and `main.rs` to be simple.
- `lib.rs` should export functions and types, include strong module
  documentation; actual implementations belong in additional modules.
- Prefer small files/modules to one large file. One file per major type is best.
- Use a Rust workspace and share dependencies as workspace dependencies when
  possible.
- Use a layered design.

### Code style

- Avoid nested `if` statements. Prefer early returns, `match` arms, guard
  clauses, or small helper functions to keep the happy path left-aligned and
  readable.

### Services (apply only if a database or REST surface is added)

The v0.1 library and CLI have no database and no public REST API, so these are
dormant. They apply to the example app or any future service in this repo.

- Database access belongs in one crate, with one module per file.
- REST access should exclusively call the database crate.
- ALL endpoints must be documented with Utoipa.
- No bare identity types in Rust or exposed by the data module. Use newtypes:
  `fn add_author(author_id: AuthorId, book_id: BookId)` instead of
  `fn add_author(author_id: i32, book_id: i32)`.

Apply the spirit of the newtype rule to identifiers in `insular` itself
(`Span`, `ComponentPath`, `TagName`, `SlotName`) where mixing up two strings
would be a realistic bug.

## Non-negotiable invariants (`PLAN.md` §2)

1. Output is escaped by default. Only `:html` and `mrk::Node::Raw` are raw.
2. Core crates take no third-party dependencies.
3. `insular` emits `mrk` types; it does not define a competing markup tree.
4. Component tags resolve only from explicit imports.
5. Errors carry `file:line:col`; the interpreter and (in 0.2) the macro must
   never panic on malformed input.
6. Source whitespace is preserved in rendered output.
7. Builds are reproducible: the same inputs produce byte-identical output in
   sorted traversal order.
8. A build writes only inside `out`; cleaning `out` is guarded by the safety
   checks in `PLAN.md` §7.8.

## Review checklist

- [ ] Tests were written before the implementation and cover the relevant §9
      table (including §9.8 for site work).
- [ ] New public items and modules have RustDoc.
- [ ] No new dependency without an entry in `PLAN.md` §11 and §14.
- [ ] A site build is byte-reproducible and a failed analysis writes nothing.
- [ ] `PLAN.md` reflects what was actually built.
- [ ] Code-review was performed as the final step before publishing or tagging a
      release; nested `if` statements and other style regressions were addressed.
