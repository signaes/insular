# insular-email

Email-safe HTML rendering for [insular](https://github.com/signaes/insular)
components. It composes `.html` templates or static `.tsx` email components and
templates, strips islands, salt, bridge, and `data-insular-*` runtime artifacts,
and produces HTML suitable for email clients. Built-in components and the
boilerplate body style render inline styles from a named token table (the
documented CSS-05 exception for email clients). TSX email authoring uses the
static `defineEmail` contract from `@insular/email` for props, slots,
conditionals and lists; browser-only features report located diagnostics.

> **Status: alpha / active development.** APIs may change before 1.0.

## Documentation

- [Repository README](https://github.com/signaes/insular#readme)
- [Email guide](https://github.com/signaes/insular/blob/main/crates/insular-cli/docs/email.md)
- [API documentation](https://docs.rs/insular-email)

## License

MIT
