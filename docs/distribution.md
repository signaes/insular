# Component distribution

Versioned components can be packaged, shared, and installed across projects.

## Layout of a versioned component

```
components/button/
├── manifest.json          # { "name": "button", "version": "1.0.0" }
├── button.html            # current development source
├── button.css
├── button.js              # or button.ts; package compiles TS to JS
└── dist/
    └── v1.0.0/
        ├── manifest.json  # includes SHA-256 hashes
        ├── button.html
        ├── button.css
        └── button.js
```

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
