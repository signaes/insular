# Component distribution

Versioned components can be packaged, shared, and installed across projects.

## Layout of a versioned component

Versioned components live in a directory under `components/`.

### HTML component layout

```
components/button/
├── manifest.json          # { "name": "button", "version": "1.0.0" }
├── button.html            # current development source
├── button.css
├── button.ts              # behavior TypeScript sibling; package compiles it to JS
├── types.ts               # optional type-only Props sidecar for HTML
└── dist/
    └── v1.0.0/
        ├── manifest.json  # includes SHA-256 hashes
        ├── button.html
        ├── button.css
        ├── button.js
        └── types.ts       # optional sidecar, copied and hashed
```

Manifests are validated in one pass: every missing or wrong-typed field and
entry is reported together, in stable field order, naming each field. Root
manifests require `name` and `version` (plus optional `dependencies`); version
manifests also require `hash` and `files`.

### TSX component layout

A TSX component directory uses `<name>.tsx` as its template source. The
manifest `name` is the component tag (lowercase letters, digits, and hyphens),
and package copies the `.tsx` source unchanged alongside any `.css`:

```
components/counter/
├── manifest.json          # { "name": "counter", "version": "1.0.0" }
├── counter.tsx            # defineComponent({ name: "counter", ... })
├── counter.css
└── dist/
    └── v1.0.0/
        ├── manifest.json  # includes SHA-256 hashes
        ├── counter.tsx
        └── counter.css
```

The consumer site compiles the TSX when it builds or serves views; package does
not transpile it.

### Optional prop sidecar (`types.ts`)

An HTML component can opt into typed props with a type-only sidecar. A
directory component (including a versioned component) keeps it at
`types.ts` beside `<name>.html`; a flat site component uses
`<name>.types.ts` beside `<name>.html`. The sidecar exports only `Props`
(plus optional local type helpers); value imports and value exports are
rejected with located diagnostics.

```ts
// components/button.types.ts (flat) or components/button/types.ts (directory)
export type Props = {
  label: string;
  tone?: "neutral" | "accent";
};
```

Layout examples:

```
components/
├── button.html
├── button.types.ts        # optional type-only Props sidecar (flat component)
├── button.css
└── button.ts

components/button/
├── manifest.json
├── button.html
├── types.ts               # optional type-only Props sidecar (directory component)
├── button.css
├── button.ts
└── dist/v1.0.0/…
```

`insular component package` validates the sidecar and copies it into
`dist/v<version>/types.ts`, recording its hash in the version manifest so
`component add`, `update`, and `downgrade` install it and verify it like any
other component file. `component clone` fetches the root `types.ts` (or a
flat `<name>.types.ts`) and writes it as `types.ts` in the cloned directory
component. The component hash and `insular.lock.json` entry therefore cover
the sidecar contract too. See
[Components — Typed prop sidecars](./components.md#typed-prop-sidecars-typests)
for the template, TSX, and fixture behavior.

## Packaging a version

```sh
cd components/button
insular component package
```

This writes `dist/v<version>/` and updates both manifests with hashes. Use
`--bump [<version>]` to publish a new version:

```sh
insular component package --bump 1.1.0
```

### Packaging a TSX component

A TSX component follows the same manifest layout with `<name>.tsx` as its
template source. Package copies the `.tsx` source into `dist/v<version>/`
unchanged and records its hash in the version manifest, alongside any `.css`
file. The consumer site compiles the TSX when it builds or serves its views.

```sh
# components/counter/manifest.json: {"name":"counter","version":"1.0.0"}
insular component package              # writes dist/v1.0.0/counter.tsx
insular component add ../counter       # installs dist/v1.0.0/counter.tsx
insular component clone ../counter     # writes components/counter/counter.tsx
```

Versioned TSX components are imported through the same component directory as
HTML versioned components and render through their precompiled templates. Both
the manifest's default version and the `:version` directive work.

## Adding a component

```sh
insular component add https://example.com/components/button
```

The command:

1. Fetches the remote `manifest.json`.
2. Resolves the default version.
3. Downloads the files into `components/button/v<version>/`.
4. Records the component in `insular.lock.json`.
5. Verifies SHA-256 hashes.

To install under a different local name:

```sh
insular component add https://example.com/components/button --as shadcn-button
```

### Adding from a git repository

Components can also live in a git repository. This is useful for private
component libraries or for tracking components alongside their source code.

```sh
insular component add git@github.com:acme/ui.git
insular component add https://github.com/acme/ui.git
```

insular shells out to your existing `git` CLI, so authentication uses your
normal git configuration: SSH agent for `git@` URLs and git credential helpers
for HTTPS. By default the repository's default branch is used and the component
is read from the repository root.

Pin a specific ref or subdirectory:

```sh
insular component add git@github.com:acme/ui.git --tag v1.2.0
insular component add git@github.com:acme/ui.git --branch main
insular component add git@github.com:acme/ui.git --rev a1b2c3d
insular component add git@github.com:acme/ui.git --path packages/button
```

### Adding TSX components from a URL or git

`insular component add` verifies hashes for every file listed in the version
manifest, so a `.tsx` component and an HTML component's `types.ts` sidecar are
installed from a registry URL, local path, or git repository the same way:

```sh
insular component add https://example.com/components/counter
insular component add git@github.com:acme/ui.git --path components/counter --tag v1.0.0
```

`insular component clone` fetches the component's root development files,
including `<name>.tsx`; `--as` renames the fork and its `.tsx` file. URLs and git
repositories both use the same `Source` resolution path:

```sh
insular component clone https://example.com/components/counter --as my-counter
insular component clone git@github.com:acme/ui.git --path components/counter --as my-counter
```

Only one of `--tag`, `--branch`, or `--rev` may be given. When a ref is pinned,
`update` will check the same ref for a new commit SHA.

## Cloning a component

Clone creates an editable local fork:

```sh
insular component clone https://example.com/components/button --as my-button
```

Cloned components are not tracked in the lock file; they are local source code.

Git repositories can also be cloned:

```sh
insular component clone git@github.com:acme/ui.git --as my-ui
```

Root development files copied by clone include `<name>.html`, `<name>.css`,
`<name>.tsx`, the optional type-only `types.ts` sidecar (or a flat
`<name>.types.ts` normalized to `types.ts`), and the TypeScript/JavaScript
behavior sibling (`<name>.ts` or `<name>.js`). The fork is written under the
local name; files and the `.tsx` source are renamed when `--as` is given.

## Updating

```sh
insular component update button          # to remote default version
insular component update button --version 2.0.0
insular component update --all
```

`--force` overwrites a version whose local hash differs from the remote.

For git components, `update` re-clones the tracked ref and updates the lockfile
only when the commit SHA or the ref itself changed:

```sh
insular component update button
insular component update button --branch next
insular component update button --tag v1.3.0
```

## Downgrading

```sh
insular component downgrade button --version 1.0.0
```

For git components, downgrade can move to an older ref:

```sh
insular component downgrade button --rev a1b2c3d
```

## Dependency resolution

A manifest can declare dependencies:

```json
{
  "name": "card",
  "version": "1.0.0",
  "dependencies": [
    "https://example.com/components/button"
  ]
}
```

`insular component add` resolves transitive dependencies and detects cycles.

```mermaid
flowchart LR
    A[add card] --> B[fetch card manifest]
    B --> C[resolve button dependency]
    C --> D[fetch button manifest]
    D --> E[detect cycle?]
    E -->|no| F[download all files]
    E -->|yes| G[error]
```

## Lock file

`insular.lock.json` records every component added from a remote source:

```json
{
  "components": [
    {
      "name": "button",
      "version": "1.0.0",
      "source": "https://example.com/components/button",
      "hash": "sha256:..."
    }
  ]
}
```

Git components are recorded with a `git+` source URL that includes the path,
the selected ref, and the resolved commit SHA:

```json
{
  "components": [
    {
      "name": "button",
      "version": "1.0.0",
      "source": "git+https://github.com/acme/ui.git?path=packages/button&tag=v1.2.0#abc123...",
      "hash": "sha256:...",
      "revision": "abc123..."
    }
  ]
}
```

The `revision` field stores the exact commit SHA for readability and
reproducibility. The SHA is also part of the canonical source URL after `#`.

The lock file makes installs reproducible and enables `insular component update`
and `insular component remove`.
