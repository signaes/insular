#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::topics::TOPICS;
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

#[test]
fn man_without_topic_prints_all_docs() {
    let code = run_man(None, Output::Text);
    assert_eq!(code, ExitCode::SUCCESS);
}

#[test]
fn man_with_known_topic_returns_success() {
    let code = run_man(Some("salt"), Output::Text);
    assert_eq!(code, ExitCode::SUCCESS);
}

#[test]
fn man_with_unknown_topic_returns_failure() {
    let code = run_man(Some("nope"), Output::Text);
    assert_eq!(code, ExitCode::FAILURE);
}
