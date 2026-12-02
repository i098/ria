// Ria original, no Ardia source.
//! The tests of the rows that cross the files of the module: the fixture covers each state the issue names, and
//! the placeholder store does what a press on a row asks for.

use super::placeholder::*;
use super::*;
use ria_state::drag::SplitDropSide;
use rune::PointerPress;

#[test]
fn the_fixture_has_one_row_of_each_state() {
    let ui = RowsUi::default();
    let has = |bit: u32| ui.tabs.iter().any(|r| r.flags & bit != 0);
    for bit in [
        ACTIVE,
        SELECTED,
        SLEEPING,
        LOADING,
        TAB_MUTED,
        PLAYING,
        AWAY_FROM_PIN,
        IN_SPLIT,
    ] {
        assert!(has(bit), "no row with flag {bit}");
    }
    assert!(ui.tabs.iter().any(|r| r.data.unread == 3));
    assert_eq!(ui.renaming().map(|r| r.target.id), Some("renaming".into()));
    let splits: Vec<usize> = ui
        .rows()
        .iter()
        .filter_map(|e| match e {
            RowEntry::Split(id) => ui.row(id).map(|d| d.pane_ids.len()),
            RowEntry::Tab(_) => None,
        })
        .collect();
    assert_eq!(splits, [2, 3]);
}

#[test]
fn a_closed_tab_leaves_no_row_and_a_split_of_one_pane_ends() {
    let mut ui = RowsUi::default();
    ui.close("split-b");
    assert!(ui.row("split-b").is_none());
    assert!(ui.rows().contains(&RowEntry::Tab("split-a".into())));
    assert_eq!(ui.flags("split-a") & IN_SPLIT, 0);
}

#[test]
fn an_option_press_on_a_pane_pulls_it_out_of_the_split_and_keeps_the_tab() {
    let mut ui = RowsUi::default();
    ui.close_pane("trio-b", false);
    assert_eq!(ui.row("trio-a").unwrap().pane_ids, ["trio-a", "trio-c"]);
    ui.close_pane("trio-a", true);
    assert!(ui.row("trio-a").is_some() && ui.row("trio-c").is_some());
    assert_eq!(ui.flags("trio-a") & IN_SPLIT, 0);
    assert_eq!(ui.flags("trio-c") & IN_SPLIT, 0);
}

#[test]
fn rename_commits_a_name_and_a_blank_name_clears_it() {
    let mut ui = RowsUi {
        rename: rune::TextEdit::new("  Mine "),
        ..RowsUi::default()
    };
    ui.commit_rename();
    assert_eq!(
        ui.row("renaming").unwrap().custom_title.as_deref(),
        Some("Mine")
    );
    assert!(ui.renaming().is_none());
    ui.start_rename(FIXTURE_WINDOW, tab_target("renaming"));
    assert_eq!(ui.rename.text, "Mine");
    ui.rename = rune::TextEdit::new("");
    ui.commit_rename();
    assert_eq!(ui.row("renaming").unwrap().custom_title, None);
}

#[test]
fn escape_ends_the_rename_with_no_change() {
    let mut ui = RowsUi {
        rename: rune::TextEdit::new("Other"),
        ..RowsUi::default()
    };
    ui.end_rename(&tab_target("renaming"));
    assert!(ui.renaming().is_none());
    assert_eq!(ui.row("renaming").unwrap().custom_title, None);
}

#[test]
fn activating_a_sleeping_tab_wakes_it_and_moves_the_active_flag() {
    let mut ui = RowsUi::default();
    ui.activate("sleeping");
    assert_eq!(ui.flags("sleeping") & (ACTIVE | SLEEPING | FADED), ACTIVE);
    assert_eq!(ui.flags("active") & ACTIVE, 0);
    assert_eq!(ui.flags("selected") & SELECTED, 0);
}

#[test]
fn an_option_new_tab_opens_in_a_split_with_the_active_tab() {
    let mut ui = RowsUi::default();
    ui.new_tab(true);
    let panes = ui.row("active").unwrap().pane_ids;
    assert_eq!(panes.len(), 2);
    assert_eq!(ui.flags(&panes[1]) & ACTIVE, ACTIVE);
}

#[test]
fn mute_and_return_to_pin_change_the_row() {
    let mut ui = RowsUi::default();
    ui.toggle_mute("muted");
    assert_eq!(muted_by(ui.flags("muted")), None);
    ui.toggle_mute("muted");
    assert_eq!(muted_by(ui.flags("muted")), Some(Muted::Tab));
    ui.return_to_pin("away");
    assert_eq!(ui.flags("away") & AWAY_FROM_PIN, 0);
    assert!(ui.row("away").unwrap().away_title.is_none());
}

#[test]
fn the_fixture_arms_a_drop_side_on_the_split_and_on_one_single_row() {
    let ui = RowsUi::default();
    assert_eq!(ui.split_side("split-a"), Some(SplitDropSide::Left));
    assert_eq!(ui.split_side("split-b"), None);
    assert_eq!(ui.split_side("preview"), Some(SplitDropSide::Right));
    assert_eq!(ui.split_side("active"), None);
}

#[test]
fn a_press_on_the_new_tab_row_opens_a_tab_unless_the_new_tab_bar_setting_is_on() {
    let mut ui = RowsUi::default();
    let rows = ui.rows().len();
    assert!(!ui.toggle_new_tab_bar());
    assert!(!ui.new_tab_bar);
    ui.new_tab(false);
    assert_eq!(ui.rows().len(), rows + 1);
    ui.new_tab_bar_enabled = true;
    assert!(ui.toggle_new_tab_bar() && ui.new_tab_bar);
    assert!(ui.toggle_new_tab_bar() && !ui.new_tab_bar);
}

#[test]
fn a_row_press_is_held_until_its_click_releases_it() {
    let mut ui = RowsUi::default();
    let held = ui
        .hold(FIXTURE_WINDOW, "selected", PointerPress { x: 4.0, y: 60.0 })
        .expect("a press is held");
    assert_eq!(
        held.at.as_ref().map(|at| (at.x.0, at.y.0)),
        Some((4.0, 60.0))
    );
    assert_eq!(ui.held, Some(held));
    ui.note_row_press_in();
    assert_eq!(ui.row_press_ins, 1);
    ui.click_held("selected");
    assert!(ui.held.is_none());
    assert_eq!(ui.flags("selected") & ACTIVE, ACTIVE);
}
