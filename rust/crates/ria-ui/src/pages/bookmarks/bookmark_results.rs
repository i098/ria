// Ported from ardia apps/browser/src/components/pages/bookmarkResults.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The rows the Bookmarks page lists: the children of the open folder, or the matches of the query in both roots.
//!
//! Changes from Ardia:
//! - The search text is built on each search: the `WeakMap` cache of `bookmarkResults.ts:6-12` and the memo of
//!   `listedBookmarks` keep nothing in Rust, where the view asks once per frame.
//!   shortcut: no cache of the search text; add one keyed by the store's revision when the store lands.
//! - `bookmarkAncestors(...).map(title).reverse().join(" › ")` (`BookmarkRow.tsx:55`) is [`parent_path`] here,
//!   beside the search that shows it.

use ria_state::browser::{BookmarkNode, Bookmarks};

use crate::bookmarks::bar::source::{Roots, children_of};
use crate::bookmarks::dialogs::source::{ancestors, title_of};
use crate::pages::layout::{query_words, search_text};

/// `matchingBookmarks` (`bookmarkResults.ts:14-31`): every node below the bar root, then below Other Bookmarks,
/// whose title or URL holds each word of `query`, in tree order.
pub fn matching_bookmarks(b: &Bookmarks, roots: &Roots, query: &str) -> Vec<String> {
    fn walk(b: &Bookmarks, folder: &str, words: &[String], out: &mut Vec<String>) {
        if !matches!(b.nodes.get(folder), Some(BookmarkNode::Folder { .. })) {
            return;
        }
        for id in children_of(b, folder) {
            let Some(node) = b.nodes.get(id) else {
                continue;
            };
            let text = match node {
                BookmarkNode::Url { title, url, .. } => search_text(&[title, url]),
                BookmarkNode::Folder { title, .. } => search_text(&[title, ""]),
            };
            if words.iter().all(|w| text.contains(w.as_str())) {
                out.push(id.clone());
            }
            if matches!(node, BookmarkNode::Folder { .. }) {
                walk(b, id, words, out);
            }
        }
    }
    let words = query_words(query);
    let mut out = Vec::new();
    walk(b, &roots.bar, &words, &mut out);
    walk(b, &roots.other, &words, &mut out);
    out
}

/// `listedBookmarks` (`bookmarkResults.ts:33-44`): the matches of a query that is not blank, else the children of
/// `folder`.
pub fn listed_bookmarks(
    b: &Bookmarks,
    roots: Option<&Roots>,
    folder: Option<&str>,
    query: &str,
) -> Vec<String> {
    match roots {
        Some(roots) if !query.trim().is_empty() => matching_bookmarks(b, roots, query),
        _ => folder.map_or_else(Vec::new, |f| children_of(b, f).to_vec()),
    }
}

/// The folders above `id`, the root first, joined by `›` (`BookmarkRow.tsx:55`).
pub fn parent_path(b: &Bookmarks, id: &str) -> String {
    let titles: Vec<String> = ancestors(b, id)
        .iter()
        .rev()
        .filter_map(|a| title_of(b, a))
        .collect();
    titles.join(" › ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bookmarks::bar::source::{BAR_ROOT, OTHER_ROOT, PlaceholderBar};

    fn roots() -> Roots {
        Roots {
            bar: BAR_ROOT.into(),
            other: OTHER_ROOT.into(),
        }
    }

    #[test]
    fn a_search_reaches_both_roots_by_title_and_url() {
        let b = PlaceholderBar::filled().bookmarks;
        assert_eq!(matching_bookmarks(&b, &roots(), "HACKER"), ["hn"]);
        assert_eq!(matching_bookmarks(&b, &roots(), "notion.com"), ["notion"]);
        assert_eq!(matching_bookmarks(&b, &roots(), "github ria"), ["ria"]);
        assert_eq!(parent_path(&b, "hn"), "Bookmarks Bar › Work › Reading");
    }

    #[test]
    fn a_blank_query_lists_the_folder() {
        let b = PlaceholderBar::filled().bookmarks;
        let listed = listed_bookmarks(&b, Some(&roots()), Some("work"), "  ");
        assert_eq!(listed, ["ria", "rune", "reading"]);
        assert!(listed_bookmarks(&b, Some(&roots()), Some("news"), "").is_empty());
    }
}
