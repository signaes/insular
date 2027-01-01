//! Documentation topic metadata embedded from the crate-local `docs/` directory.

/// A documentation topic.
pub(super) struct Topic {
    /// File-stem name used on the command line.
    pub(super) name: &'static str,
    /// Human-readable title.
    pub(super) title: &'static str,
    /// Markdown source, embedded at compile time.
    pub(super) source: &'static str,
}

pub(super) const TOPICS: &[Topic] = &[
    Topic {
        name: "index",
        title: "Documentation index",
        source: include_str!("../../docs/README.md"),
    },
    Topic {
        name: "architecture",
        title: "Architecture overview",
        source: include_str!("../../docs/architecture.md"),
    },
    Topic {
        name: "build-pipeline",
        title: "Build pipeline",
        source: include_str!("../../docs/build-pipeline.md"),
    },
    Topic {
        name: "bridge",
        title: "Bridge requests, fragments, and streams",
        source: include_str!("../../docs/bridge.md"),
    },
    Topic {
        name: "components",
        title: "Components",
        source: include_str!("../../docs/components.md"),
    },
    Topic {
        name: "design-system",
        title: "Design-system tokens",
        source: include_str!("../../docs/design-system.md"),
    },
    Topic {
        name: "dev",
        title: "Development server",
        source: include_str!("../../docs/dev.md"),
    },
    Topic {
        name: "distribution",
        title: "Component distribution",
        source: include_str!("../../docs/distribution.md"),
    },
    Topic {
        name: "email",
        title: "Email composition",
        source: include_str!("../../docs/email.md"),
    },
    Topic {
        name: "islands",
        title: "Islands",
        source: include_str!("../../docs/islands.md"),
    },
    Topic {
        name: "lsp",
        title: "LSP support",
        source: include_str!("../../docs/lsp.md"),
    },
    Topic {
        name: "markdown",
        title: "Components in markdown",
        source: include_str!("../../docs/markdown.md"),
    },
    Topic {
        name: "patterns",
        title: "Patterns cookbook",
        source: include_str!("../../docs/patterns.md"),
    },
    Topic {
        name: "salt",
        title: "Salt",
        source: include_str!("../../docs/salt.md"),
    },
    Topic {
        name: "view-engine",
        title: "ViewEngine",
        source: include_str!("../../docs/view-engine.md"),
    },
];
