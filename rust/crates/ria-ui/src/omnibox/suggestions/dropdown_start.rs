// Ported from ardia apps/browser/src/components/omnibox/dropdownStart.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The rows before anything is typed: the current page and four recent pages in the dropdown bar, or the recent
//! open tabs in the bar of a New Tab.
//!
//! Changes from Ardia:
//! - The hooks are functions of what the stores would give: the current tab, the history and the open tabs in
//!   the order of use. `openTabsByUse` (`state/tabs/tabShare.ts`) is the job of the source that lists them.
//! - Ria has no `TabPin` type yet; [`OpenTab::pin`] says only where a pinned tab sits.

use std::collections::HashSet;

use ria_core::omnibox::open_tabs::{OpenTabRow, recent_tab_suggestions};
use ria_core::omnibox::suggestion::{HistoryRow, SourceTab, Suggestion};
use ria_state::omnibox::CommandBarStart;
use ria_state::shared::url::without_fragment;

/// `RECENT` (`dropdownStart.ts:12`).
pub const RECENT: usize = 4;
/// `DEFAULT_COMMAND_BAR_TABS` (`state/omnibox/commandBarStart.ts:8`).
pub const DEFAULT_COMMAND_BAR_TABS: usize = 8;

/// Where a pinned tab sits (`TabPin.as`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinPlace {
    /// A pinned row of the sidebar.
    Row,
    /// A Top App tile.
    TopApp,
}

/// An open tab of the window, with the time it was last active.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenTab {
    pub row: OpenTabRow,
    pub pin: Option<PinPlace>,
}

/// `useDropdownStart` (`dropdownStart.ts:14-33`): the current page, then up to four other pages of the history,
/// the latest visit first, one per address without its fragment.
pub fn dropdown_start(
    enabled: bool,
    current: Option<&SourceTab>,
    history: &[HistoryRow],
) -> Vec<Suggestion> {
    if !enabled {
        return Vec::new();
    }
    let url = current.map_or("", |t| t.url.as_str());
    let mut seen: HashSet<String> = HashSet::new();
    if !url.is_empty() {
        seen.insert(without_fragment(url));
    }
    let mut by_visit: Vec<&HistoryRow> = history.iter().collect();
    by_visit.sort_by(|a, b| b.last_visit.total_cmp(&a.last_visit));
    let mut out = Vec::new();
    if let Some(tab) = current.filter(|_| !url.is_empty()) {
        out.push(Suggestion::Page {
            url: tab.url.clone(),
            title: tab.title.clone(),
            favicon: tab.favicon.clone(),
            tab_id: None,
            bookmarked: false,
            visited: false,
        });
    }
    for h in by_visit {
        if !seen.insert(without_fragment(&h.url)) {
            continue;
        }
        out.push(Suggestion::Page {
            url: h.url.clone(),
            title: h.title.clone(),
            favicon: h.favicon.clone(),
            tab_id: None,
            bookmarked: false,
            visited: true,
        });
        if out.len() == RECENT + usize::from(!url.is_empty()) {
            break;
        }
    }
    out
}

/// `keepsOpenTab` (`commandBarStart.ts:41-44`).
fn keeps_open_tab(start: &CommandBarStart, pin: Option<PinPlace>) -> bool {
    let open = start.open_tabs.as_ref();
    match pin {
        None => true,
        Some(PinPlace::Row) => !open.and_then(|o| o.hide_pinned).unwrap_or(false),
        Some(PinPlace::TopApp) => !open.and_then(|o| o.hide_top_apps).unwrap_or(false),
    }
}

/// `commandBarTabLimit` (`commandBarStart.ts:46`).
fn command_bar_tab_limit(start: &CommandBarStart) -> usize {
    start
        .open_tabs
        .as_ref()
        .and_then(|o| o.limit.as_ref())
        .map_or(DEFAULT_COMMAND_BAR_TABS, |n| n.0.max(0.0) as usize)
}

/// `useOpenTabsStart` (`dropdownStart.ts:37-52`): the open tabs by their last use, without the active tab, up to
/// the limit of the start setting.
pub fn open_tabs_start(
    enabled: bool,
    tabs: &[OpenTab],
    active: Option<&str>,
    start: &CommandBarStart,
) -> Vec<Suggestion> {
    if !enabled {
        return Vec::new();
    }
    let limit = command_bar_tab_limit(start);
    if limit == 0 {
        return Vec::new();
    }
    let rows: Vec<OpenTabRow> = tabs
        .iter()
        .filter(|t| keeps_open_tab(start, t.pin))
        .map(|t| t.row.clone())
        .collect();
    recent_tab_suggestions(&rows, active, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_state::omnibox::CommandBarStartOpenTabs;

    fn visit(url: &str, last_visit: f64) -> HistoryRow {
        HistoryRow {
            url: url.into(),
            title: url.into(),
            favicon: None,
            visits: 1.0,
            last_visit,
        }
    }

    fn urls(rows: &[Suggestion]) -> Vec<&str> {
        rows.iter().filter_map(Suggestion::url).collect()
    }

    #[test]
    fn the_start_is_the_page_and_four_other_recent_pages() {
        let tab = SourceTab {
            id: "t".into(),
            url: "https://now.test/#a".into(),
            title: "Now".into(),
            custom_title: None,
            favicon: None,
        };
        let history = [
            visit("https://a.test", 1.0),
            visit("https://now.test/#b", 9.0),
            visit("https://b.test#x", 8.0),
            visit("https://b.test#y", 7.0),
            visit("https://c.test", 6.0),
            visit("https://d.test", 5.0),
            visit("https://e.test", 4.0),
        ];
        assert_eq!(
            urls(&dropdown_start(true, Some(&tab), &history)),
            [
                "https://now.test/#a",
                "https://b.test#x",
                "https://c.test",
                "https://d.test",
                "https://e.test"
            ]
        );
        assert_eq!(urls(&dropdown_start(true, None, &history)).len(), RECENT);
        assert!(dropdown_start(false, Some(&tab), &history).is_empty());
    }

    #[test]
    fn the_open_tabs_start_skips_the_active_and_hidden_pins() {
        let tab = |id: &str, at: f64, pin| OpenTab {
            row: OpenTabRow {
                id: id.into(),
                url: format!("https://{id}.test"),
                title: id.into(),
                favicon: None,
                last_active_at: at,
            },
            pin,
        };
        let tabs = [
            tab("a", 1.0, None),
            tab("b", 3.0, Some(PinPlace::Row)),
            tab("c", 2.0, None),
            tab("d", 4.0, None),
        ];
        let start = CommandBarStart {
            open_tabs: Some(CommandBarStartOpenTabs {
                hide_pinned: Some(true),
                hide_top_apps: None,
                limit: None,
            }),
        };
        assert_eq!(
            urls(&open_tabs_start(true, &tabs, Some("d"), &start)),
            ["https://c.test", "https://a.test"]
        );
        let none = CommandBarStart {
            open_tabs: Some(CommandBarStartOpenTabs {
                limit: Some(0.0.into()),
                ..CommandBarStartOpenTabs::default()
            }),
        };
        assert!(open_tabs_start(true, &tabs, None, &none).is_empty());
    }
}
