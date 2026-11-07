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

## Cloning a component

Clone creates an editable local fork:

```sh
insular component clone https://example.com/components/button --as my-button
```

Cloned components are not tracked in the lock file; they are local source code.

## Updating

```sh
insular component update button          # to remote default version
insular component update button --version 2.0.0
insular component update --all
```

`--force` overwrites a version whose local hash differs from the remote.

## Downgrading

```sh
insular component downgrade button --version 1.0.0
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

The lock file makes installs reproducible and enables `insular component update`
and `insular component remove`.
