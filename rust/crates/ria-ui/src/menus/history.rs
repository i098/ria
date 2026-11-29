// Ported from ardia apps/browser/src/state/history/historyMenus.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The menu of history rows (`historyMenus.ts`): one page, or the selected pages with a removal that asks first.
//!
//! Changes from Ardia:
//! - The confirmation is a sheet of the menus screen, over the fixture, not the app's confirm dialog.

use super::bookmarks::{copy_link_items, open_all_items, open_link_items};
use super::source::{ContextMenuSource, MenuItem, sections};

/// `confirmRemoveSelected` (`historyMenus.ts:3-12`): the title, message and button of the confirmation.
pub const CONFIRM_TITLE: &str = "Remove selected items?";
pub const CONFIRM_MESSAGE: &str = "Are you sure you want to delete these pages from your history?";
pub const CONFIRM_BUTTON: &str = "Remove";

/// `historyRowMenuItems` (`historyMenus.ts:14-22`).
pub fn history_row_menu_items(count: usize) -> Vec<MenuItem> {
    if count > 1 {
        return sections(vec![
            open_all_items(count, Some(count)),
            copy_link_items(count),
            vec![
                MenuItem::new("remove", format!("Remove {count} Pages from History…"))
                    .symbol("trash"),
            ],
        ]);
    }
    let mut copy = copy_link_items(1);
    copy.push(MenuItem::new("more", "More from This Site").symbol("magnifyingglass"));
    sections(vec![
        open_link_items(true),
        copy,
        vec![MenuItem::new("remove", "Remove from History").symbol("trash")],
    ])
}

/// `openHistoryRowMenu` (`historyMenus.ts:24-33`): removing more than one page asks first.
pub fn run(s: &mut ContextMenuSource, rows: &[usize], choice: &str) -> String {
    if choice == "remove" {
        if rows.len() > 1 {
            s.confirm = Some(rows.to_vec());
            return format!("Asking before removing {} pages", rows.len());
        }
        return remove(s, rows);
    }
    let title = rows
        .first()
        .and_then(|&i| s.history.get(i))
        .map_or("", |(t, _)| t.as_str());
    format!("History menu: {choice} on “{title}”")
}

/// Remove `rows` from the fixture history.
pub fn remove(s: &mut ContextMenuSource, rows: &[usize]) -> String {
    let mut i = 0;
    s.history.retain(|_| {
        i += 1;
        !rows.contains(&(i - 1))
    });
    format!(
        "Removed {} from History",
        if rows.len() == 1 {
            "1 page".into()
        } else {
            format!("{} pages", rows.len())
        }
    )
}

#[cfg(test)]
mod tests {
    use super::super::source::{MenuAction, MenuKind, context_menus_fixture};
    use super::*;

    #[test]
    fn one_page_has_more_from_site_and_many_count_in_titles() {
        let one = history_row_menu_items(1);
        assert!(one.iter().any(|i| i.id == "more"));
        assert!(one.iter().any(|i| i.title == "Remove from History"));
        let many = history_row_menu_items(2);
        assert_eq!(many[0].title, "Open 2 in New Tabs");
        assert!(
            many.iter()
                .any(|i| i.title == "Remove 2 Pages from History…")
        );
    }

    #[test]
    fn removing_many_waits_for_the_confirmation() {
        let mut s = context_menus_fixture();
        run(&mut s, &[0, 2], "remove");
        assert_eq!(s.history.len(), 3);
        s.apply(MenuAction::Confirm(false));
        assert_eq!(s.history.len(), 3);
        run(&mut s, &[0, 2], "remove");
        s.apply(MenuAction::Confirm(true));
        assert_eq!(
            s.history,
            [(
                "Tram 28".to_owned(),
                "https://guide.example.com/tram-28".to_owned()
            )]
        );
        s.apply(MenuAction::Open {
            kind: MenuKind::History(vec![0]),
            at: [0.0, 0.0],
        });
        assert!(s.open.is_some());
    }
}
