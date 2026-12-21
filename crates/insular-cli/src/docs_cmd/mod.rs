//! Embedded documentation viewer.
//!
//! All user-facing documentation from the crate-local `docs/` directory is embedded
//! in the binary at compile time, so the docs are available even when the
//! repository source is not. Use `insular docs <topic>` to read a topic, `insular docs
//! --list` to list topics, `insular docs --search <term>` to search across every
//! topic, and `insular man` to print the full manual.

mod topics;

#[cfg(test)]
mod tests;

use std::process::ExitCode;

use crate::output::Output;

use topics::TOPICS;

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

/// Run the `man` command: print the full manual, or a single topic if named.
pub fn run_man(topic: Option<&str>, output: Output) -> ExitCode {
    if let Some(name) = topic {
        match TOPICS.iter().find(|t| t.name == name) {
            Some(topic) => {
                output.print_text(topic.source);
                ExitCode::SUCCESS
            }
            None => {
                output.error(&format!("unknown documentation topic: {name}"));
                output.print_text("run `insular docs --list` to see available topics");
                ExitCode::FAILURE
            }
        }
    } else {
        print_all_docs(output)
    }
}

fn print_all_docs(output: Output) -> ExitCode {
    for (i, topic) in TOPICS.iter().enumerate() {
        if i > 0 {
            output.print_text("\n\n---\n");
        }
        output.print_text(&format!("# {}\n", topic.title));
        output.print_text(topic.source);
    }
    ExitCode::SUCCESS
}

fn search_docs(term: &str, output: Output) -> ExitCode {
    let lower_term = term.to_lowercase();
    let mut matches = 0;

    for topic in TOPICS {
        let mut hit_in_topic = false;

        for (line_number, line) in topic.source.lines().enumerate() {
            if !line.to_lowercase().contains(&lower_term) {
                continue;
            }

            if !hit_in_topic {
                output.print_text(&format!("\n# {}\n", topic.title));
                hit_in_topic = true;
            }
            output.print_text(&format!("{}: {}", line_number + 1, line));
            matches += 1;
        }
    }

    if matches == 0 {
        output.print_text(&format!("no matches found for '{term}'"));
        return ExitCode::FAILURE;
    }

    output.print_text(&format!("\n{matches} line(s) matched '{term}'"));
    ExitCode::SUCCESS
}
