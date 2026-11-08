//! Embedded documentation viewer.

use std::process::ExitCode;

use crate::output::Output;

/// A documentation topic.
struct Topic {
    /// File-stem name used on the command line.
    name: &'static str,
    /// Human-readable title.
    title: &'static str,
    /// Markdown source, embedded at compile time.
    source: &'static str,
}

const TOPICS: &[Topic] = &[
    Topic {
        name: "index",
        title: "Documentation index",
        source: include_str!("../../../docs/README.md"),
    },
    Topic {
        name: "architecture",
        title: "Architecture overview",
        source: include_str!("../../../docs/architecture.md"),
    },
    Topic {
        name: "build-pipeline",
        title: "Build pipeline",
        source: include_str!("../../../docs/build-pipeline.md"),
    },
    Topic {
        name: "islands",
        title: "Islands",
        source: include_str!("../../../docs/islands.md"),
    },
    Topic {
        name: "salt",
        title: "Salt",
        source: include_str!("../../../docs/salt.md"),
    },
    Topic {
        name: "view-engine",
        title: "ViewEngine",
        source: include_str!("../../../docs/view-engine.md"),
    },
    Topic {
        name: "distribution",
        title: "Component distribution",
        source: include_str!("../../../docs/distribution.md"),
    },
];

/// Run the docs viewer.
pub fn run(topic: Option<&str>, list: bool, output: Output) -> ExitCode {
    if list {
        output.print_text("Documentation topics:");
        for topic in TOPICS {
            output.print_text(&format!("  {} - {}", topic.name, topic.title));
        }
        return ExitCode::SUCCESS;
    }

    let topic_name = topic.unwrap_or("index");
    match TOPICS.iter().find(|t| t.name == topic_name) {
        Some(topic) => {
            output.print_text(topic.source);
            ExitCode::SUCCESS
        }
        None => {
            output.error(&format!("unknown documentation topic: {topic_name}"));
            output.print_text("run `insular docs --list` to see available topics");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_topic_exists() {
        assert!(TOPICS.iter().any(|t| t.name == "index"));
    }

    #[test]
    fn all_topics_have_content() {
        for topic in TOPICS {
            assert!(!topic.source.is_empty(), "{} is empty", topic.name);
        }
    }

    #[test]
    fn unknown_topic_returns_failure() {
        let code = run(Some("nope"), false, Output::Text);
        assert_eq!(code, ExitCode::FAILURE);
    }

    #[test]
    fn list_returns_success() {
        let code = run(None, true, Output::Text);
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn known_topic_returns_success() {
        let code = run(Some("salt"), false, Output::Text);
        assert_eq!(code, ExitCode::SUCCESS);
    }
}
