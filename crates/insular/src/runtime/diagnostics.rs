//! Shared diagnostic messages.

/// Diagnostic message when a page has named slot fillers but no layout.
pub(crate) const ORPHAN_NAMED_SLOT_MESSAGE: &str =
    "page has top-level `<template slot=\"...\">` but no layout is selected";
