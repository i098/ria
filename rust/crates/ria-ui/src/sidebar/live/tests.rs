// Ported from ardia apps/browser/src/state/live/folderOptions.test.mjs at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The pure row tests of `folderOptions.test.mjs`, and the close control of a live row.

use std::collections::HashSet;

use ria_state::live::{LiveFolder, LiveItem, LiveItemSection};

use super::item::{RowControl, row_control};
use super::provider::{
    FolderRow, LiveTab, PAGE_SIZE, SavedOptions, folder_rows, live_tab_open, sample_live_folder,
    sample_pull_requests, sample_stacks, stack_members, with_option_defaults,
};

fn ids(items: &[LiveItem]) -> Vec<&str> {
    items.iter().map(|it| it.id.as_str()).collect()
}

#[test]
fn stacked_pull_requests_make_one_row_in_position_order() {
    let rows = folder_rows(
        &sample_live_folder(),
        &sample_stacks(),
        &HashSet::new(),
        PAGE_SIZE,
    );
    assert_eq!(rows.len(), 1);
    let FolderRow::Stack { id, items, .. } = &rows[0] else {
        panic!("expected a stack row, got {:?}", rows[0]);
    };
    assert_eq!(id, "stack:drag");
    assert_eq!(ids(items), ["st-1", "st-2", "st-3"]);
}

#[test]
fn ungrouped_stacks_make_one_row_per_pull_request() {
    let folder = LiveFolder {
        group_stacks: false,
        ..sample_live_folder()
    };
    let rows = folder_rows(&folder, &sample_stacks(), &HashSet::new(), PAGE_SIZE);
    let keys: Vec<&str> = rows.iter().map(FolderRow::key).collect();
    assert_eq!(keys, ["st-3", "st-1", "st-2"]);
    assert!(rows.iter().all(|r| matches!(r, FolderRow::Item { .. })));
}

#[test]
fn an_old_folder_loads_with_stacks_grouped_and_completed_shown() {
    let old = LiveFolder {
        group_stacks: false,
        show_completed: false,
        ..sample_live_folder()
    };
    let loaded = with_option_defaults(old, SavedOptions::default());
    assert!(loaded.group_stacks);
    assert!(loaded.show_completed);
    let kept = with_option_defaults(
        sample_live_folder(),
        SavedOptions {
            group_stacks: Some(false),
            ..SavedOptions::default()
        },
    );
    assert!(!kept.group_stacks, "a saved choice wins over the default");
}

#[test]
fn a_page_stops_at_8_rows_and_adds_a_show_more_row() {
    let folder = sample_live_folder();
    let items = sample_pull_requests();
    let rows = folder_rows(&folder, &items, &HashSet::new(), PAGE_SIZE);
    let review: Vec<&FolderRow> = rows
        .iter()
        .skip_while(|r| r.key() != "h:review")
        .skip(1)
        .take_while(|r| !matches!(r, FolderRow::Header { .. }))
        .collect();
    assert_eq!(review.len(), PAGE_SIZE + 1);
    assert_eq!(
        review.last(),
        Some(&&FolderRow::More {
            key: "m:review".into(),
            section: "review".into(),
            count: 2,
        })
    );
    let all = HashSet::from([super::provider::show_all_key(&folder.id, "review")]);
    let rows = folder_rows(&folder, &items, &all, PAGE_SIZE);
    assert!(!rows.iter().any(|r| matches!(r, FolderRow::More { .. })));
    assert_eq!(rows.len(), 4 + 1 + 10 + 1 + 1);
}

#[test]
fn a_stack_split_across_sections_counts_as_open_when_one_member_is_open() {
    let mut spanning = sample_stacks();
    spanning[1].section = Some(LiveItemSection::Review);
    let rows = folder_rows(&sample_live_folder(), &spanning, &HashSet::new(), PAGE_SIZE);
    let header = rows
        .iter()
        .find_map(|r| match r {
            FolderRow::Stack { items, .. } => Some(items),
            _ => None,
        })
        .unwrap();
    assert_eq!(ids(header), ["st-2", "st-3"]);
    let tabs = [LiveTab {
        tab_id: "t".into(),
        folder_id: "lf-prs".into(),
        item_id: "st-1".into(),
        away: false,
    }];
    let section: Vec<&str> = header.iter().map(|it| it.id.as_str()).collect();
    assert!(
        !live_tab_open(&tabs, "lf-prs", &section),
        "the header's own section has no open tab"
    );
    let members: Vec<&str> = stack_members(&spanning, "stack:drag")
        .iter()
        .map(|it| it.id.as_str())
        .collect();
    assert_eq!(members, ["st-3", "st-1", "st-2"]);
    assert!(live_tab_open(&tabs, "lf-prs", &members));
}

#[test]
fn the_close_control_closes_a_tab_else_hides_an_unopened_pull_request() {
    let pr = &sample_pull_requests()[0];
    assert_eq!(
        row_control(pr, Some("t1"), true),
        Some(RowControl::CloseTab("t1".into()))
    );
    assert_eq!(row_control(pr, None, false), Some(RowControl::Hide));
    assert_eq!(row_control(pr, None, true), None);
    let doc = LiveItem {
        pr: None,
        ..pr.clone()
    };
    assert_eq!(row_control(&doc, None, false), None);
}
