//! Embedded documentation viewer.
//!
//! All user-facing documentation from the `docs/` directory is embedded in the
//! binary at compile time, so the docs are available even when the repository
//! source is not. Use `insular docs <topic>` to read a topic, `insular docs
//! --list` to list topics, and `insular docs --search <term>` to search across
//! every topic.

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
        name: "components",
        title: "Components",
        source: include_str!("../../../docs/components.md"),
    },
    Topic {
        name: "design-system",
        title: "Design-system tokens",
        source: include_str!("../../../docs/design-system.md"),
    },
    Topic {
        name: "distribution",
        title: "Component distribution",
        source: include_str!("../../../docs/distribution.md"),
    },
    Topic {
        name: "email",
        title: "Email composition",
        source: include_str!("../../../docs/email.md"),
    },
    Topic {
        name: "islands",
        title: "Islands",
        source: include_str!("../../../docs/islands.md"),
    },
    Topic {
        name: "lsp",
        title: "LSP support",
        source: include_str!("../../../docs/lsp.md"),
    },
    Topic {
        name: "patterns",
        title: "Patterns cookbook",
        source: include_str!("../../../docs/patterns.md"),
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
];

/// Run the docs viewer.
pub fn run(topic: Option<&str>, list: bool, search: Option<&str>, output: Output) -> ExitCode {
    if list {
        output.print_text("Documentation topics:");
        for topic in TOPICS {
            output.print_text(&format!("  {} - {}", topic.name, topic.title));
        }
        return ExitCode::SUCCESS;
    }

    if let Some(term) = search {
        return search_docs(term, output);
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

fn search_docs(term: &str, output: Output) -> ExitCode {
    let lower_term = term.to_lowercase();
    let mut matches = 0;

    for topic in TOPICS {
        let mut hit_in_topic = false;
        for (line_number, line) in topic.source.lines().enumerate() {
            if line.to_lowercase().contains(&lower_term) {
                if !hit_in_topic {
                    output.print_text(&format!("\n# {}\n", topic.title));
                    hit_in_topic = true;
                }
                output.print_text(&format!("{}: {}", line_number + 1, line));
                matches += 1;
            }
        }
    }

    if matches == 0 {
        output.print_text(&format!("no matches found for '{term}'"));
        return ExitCode::FAILURE;
    }

    output.print_text(&format!("\n{matches} line(s) matched '{term}'"));
    ExitCode::SUCCESS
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
        let code = run(Some("nope"), false, None, Output::Text);
        assert_eq!(code, ExitCode::FAILURE);
    }

    #[test]
    fn list_returns_success() {
        let code = run(None, true, None, Output::Text);
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn known_topic_returns_success() {
        let code = run(Some("salt"), false, None, Output::Text);
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn search_finds_matches() {
        let code = run(None, false, Some("component"), Output::Text);
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn search_without_matches_returns_failure() {
        let code = run(None, false, Some("xyzzy-not-in-docs"), Output::Text);
        assert_eq!(code, ExitCode::FAILURE);
    }
}
