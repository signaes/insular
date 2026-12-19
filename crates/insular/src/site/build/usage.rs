//! Per-page island and salt usage collection.

use std::collections::BTreeSet;

use crate::site::island_assets;
use crate::site::pipeline::render::RenderedPage;
use crate::site::salt_assets::{self, SaltUsage};

pub(super) struct PageUsage {
    pub(super) page_islands: Vec<BTreeSet<String>>,
    pub(super) all_islands: BTreeSet<String>,
    pub(super) page_salt: Vec<SaltUsage>,
    pub(super) any_salt: bool,
}

pub(super) fn collect_page_usage(rendered_pages: &[RenderedPage]) -> PageUsage {
    let mut page_islands: Vec<BTreeSet<String>> = Vec::with_capacity(rendered_pages.len());
    let mut all_islands: BTreeSet<String> = BTreeSet::new();
    let mut page_salt: Vec<SaltUsage> = Vec::with_capacity(rendered_pages.len());
    let mut any_salt = false;

    for page in rendered_pages {
        let names = island_assets::collect_island_names_from_nodes(&page.nodes);

        for name in &names {
            all_islands.insert(name.clone());
        }
        page_islands.push(names);

        let salt = salt_assets::collect_usage_from_nodes(&page.nodes);
        any_salt |= !salt.is_empty();
        page_salt.push(salt);
    }

    PageUsage {
        page_islands,
        all_islands,
        page_salt,
        any_salt,
    }
}
