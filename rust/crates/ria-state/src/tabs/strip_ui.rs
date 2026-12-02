// Ported from ardia apps/browser/src/state/tabs/stripHover.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The passing state of the tab strip: the hover card, the background-tab notice of each window, and the back and
//! forward history menu.
//!
//! Changes from Ardia:
//! - The notice functions of `newTabNotice.ts` and the menu-closing functions of `navigation.ts` are here too.
//! - `useStripHover`, `useNewTabNotices` and `useHistoryMenu` are the `hover`, `notices` and `menu` fields of
//!   `tabs::State`.
//! - The state crate has no timers. `stripChipEntered` records the pointed chip; the host measures the chip after
//!   `STRIP_HOVER_DELAY_MS.show` and writes the card with [`show_hover`]. A notice stays until the host sends
//!   `clearNewTabNotice` after `NEW_TAB_NOTICE_MS`, which [`hold_new_tab_notice`] tells it to hold or restart.
//! - `openHistoryMenu` reads the engine's navigation entries, so it stays with the engine slice; closing is here.

use std::cell::{Cell, RefCell};

use super::{NewTabNotice, State, StripHover};
use crate::browser::{BrowserState, active_tab_id};
use crate::kernel::Number;

pub const STRIP_HOVER_SHOW_MS: f64 = 500.0;
pub const STRIP_HOVER_LEAVE_MS: f64 = 160.0;
pub const NEW_TAB_NOTICE_MS: f64 = 3500.0;

#[derive(Clone)]
struct Pointed {
    window_id: String,
    tab_id: String,
}

thread_local! {
    static POINTED: RefCell<Option<Pointed>> = const { RefCell::new(None) };
    static PRESSED_TAB: RefCell<Option<String>> = const { RefCell::new(None) };
    static TICKET: Cell<u64> = const { Cell::new(0) };
    static NOTICE_SEQ: Cell<f64> = const { Cell::new(0.0) };
}

fn bump() -> u64 {
    let n = TICKET.get() + 1;
    TICKET.set(n);
    n
}

fn hide(t: &mut State) {
    if t.hover.is_some() {
        t.hover = None;
    }
}

fn pointed_at(window_id: &str, tab_id: Option<&str>) -> bool {
    POINTED.with_borrow(|p| {
        p.as_ref()
            .is_some_and(|p| p.window_id == window_id && tab_id.is_none_or(|t| p.tab_id == t))
    })
}

/// `stripChipEntered`: the ticket that a later [`show_hover`] must carry, or `None` when no card shows.
pub fn strip_chip_entered(
    t: &mut State,
    s: &BrowserState,
    window_id: &str,
    tab_id: &str,
) -> Option<u64> {
    POINTED.set(Some(Pointed {
        window_id: window_id.to_owned(),
        tab_id: tab_id.to_owned(),
    }));
    if PRESSED_TAB.with_borrow(|p| p.as_deref() == Some(tab_id)) {
        return None;
    }
    PRESSED_TAB.set(None);
    if !s.settings.show_tab_hover_menu {
        hide(t);
        return None;
    }
    Some(bump())
}

/// The `show` step of `stripChipEntered`: put up the card when the chip is still the pointed one.
pub fn show_hover(t: &mut State, s: &BrowserState, ticket: u64, hover: StripHover) {
    let current = ticket == TICKET.get() && pointed_at(&hover.window_id, Some(&hover.tab_id));
    if current && s.settings.show_tab_hover_menu {
        t.hover = Some(hover);
    }
}

/// `stripChipLeft`: whether the host must hide the card after `STRIP_HOVER_LEAVE_MS`.
pub fn strip_chip_left(window_id: &str, tab_id: &str) -> bool {
    if !pointed_at(window_id, Some(tab_id)) {
        return false;
    }
    POINTED.set(None);
    PRESSED_TAB.set(None);
    bump();
    true
}

/// `stripChipPressed`.
pub fn strip_chip_pressed(t: &mut State, tab_id: &str) {
    PRESSED_TAB.set(Some(tab_id.to_owned()));
    dismiss_strip_hover(t);
}

/// `dismissStripHover`.
pub fn dismiss_strip_hover(t: &mut State) {
    bump();
    hide(t);
}

/// `dismissStripHoverIn`.
pub fn dismiss_strip_hover_in(t: &mut State, window_id: &str) {
    if pointed_at(window_id, None) || t.hover.as_ref().is_some_and(|h| h.window_id == window_id) {
        dismiss_strip_hover(t);
    }
}

/// `stripPageOffstage`.
pub fn strip_page_offstage(t: &mut State, s: &BrowserState, window_id: &str, profile_id: &str) {
    let of_page = |tab_id: &str| {
        s.tabs
            .get(tab_id)
            .is_some_and(|x| x.profile_id == profile_id)
    };
    let pointed = POINTED.with_borrow(|p| p.clone());
    if pointed.is_some_and(|p| p.window_id == window_id && of_page(&p.tab_id)) {
        POINTED.set(None);
        bump();
    }
    if t.hover
        .as_ref()
        .is_some_and(|h| h.window_id == window_id && of_page(&h.tab_id))
    {
        hide(t);
    }
}

/// `stripChipGone`.
pub fn strip_chip_gone(t: &mut State, window_id: &str, tab_id: &str) {
    if pointed_at(window_id, Some(tab_id)) {
        POINTED.set(None);
        dismiss_strip_hover(t);
    } else if t
        .hover
        .as_ref()
        .is_some_and(|h| h.window_id == window_id && h.tab_id == tab_id)
    {
        hide(t);
    }
}

/// The settings subscription of `stripHover.ts`: turning the hover cards off dismisses the card.
pub fn after_settings_change(t: &mut State, s: &BrowserState, was_on: bool) {
    if was_on && !s.settings.show_tab_hover_menu {
        dismiss_strip_hover(t);
    }
}

/// `noteBackgroundTab`.
pub fn note_background_tab(
    t: &mut State,
    s: &BrowserState,
    window_id: &str,
    tab_id: &str,
    source_id: &str,
) {
    if tab_id.is_empty()
        || source_id.is_empty()
        || s.tabs.get(tab_id).is_none_or(|x| x.window_id != window_id)
    {
        return;
    }
    let id = NOTICE_SEQ.get() + 1.0;
    NOTICE_SEQ.set(id);
    let notice = NewTabNotice {
        id: Number(id),
        tab_id: tab_id.to_owned(),
        source_id: source_id.to_owned(),
    };
    t.notices.insert(window_id.to_owned(), Some(notice));
}

fn shown_notice<'a>(t: &'a State, window_id: &str) -> Option<&'a NewTabNotice> {
    t.notices.get(window_id).and_then(Option::as_ref)
}

/// `holdNewTabNotice`: `Some(true)` stops the host's hide timer, `Some(false)` restarts it, `None` leaves it.
pub fn hold_new_tab_notice(
    t: &State,
    window_id: &str,
    notice: &NewTabNotice,
    held: bool,
) -> Option<bool> {
    (shown_notice(t, window_id).map(|n| n.id) == Some(notice.id)).then_some(held)
}

/// `clearNewTabNotice`.
pub fn clear_new_tab_notice(t: &mut State, window_id: &str, id: Number) {
    if shown_notice(t, window_id).map(|n| n.id) == Some(id) {
        t.notices.insert(window_id.to_owned(), None);
    }
}

/// `goToNoticedTab`: the tab that the caller activates.
pub fn go_to_noticed_tab(t: &mut State, window_id: &str, notice: &NewTabNotice) -> String {
    clear_new_tab_notice(t, window_id, notice.id);
    notice.tab_id.clone()
}

/// `clearNoticesOfGoneOrShownTabs`.
pub fn clear_notices_of_gone_or_shown_tabs(t: &mut State, s: &BrowserState) {
    let done: Vec<(String, Number)> = t
        .notices
        .iter()
        .filter_map(|(w, n)| n.as_ref().map(|n| (w, n)))
        .filter(|(w, n)| {
            !s.tabs.contains_key(&n.tab_id)
                || active_tab_id(s, w, None).as_deref() == Some(&n.tab_id)
        })
        .map(|(w, n)| (w.clone(), n.id))
        .collect();
    for (w, id) in done {
        clear_new_tab_notice(t, &w, id);
    }
}

/// `closeHistoryMenu`.
pub fn close_history_menu(t: &mut State) {
    t.menu = None;
}

/// `closeHistoryMenuOf`.
pub fn close_history_menu_of(t: &mut State, tab_id: &str) {
    if t.menu.as_ref().is_some_and(|m| m.tab_id == tab_id) {
        close_history_menu(t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::{BrowserWindow, make_tab};

    fn browser() -> BrowserState {
        let mut s = BrowserState::default();
        s.settings.show_tab_hover_menu = true;
        for id in ["a", "b"] {
            s.tabs.insert(
                id.into(),
                make_tab(id.into(), "w", "p", "https://a.test/", None, 0.0),
            );
        }
        let mut w = BrowserWindow {
            id: "w".into(),
            profile_id: "p".into(),
            tab_ids: vec!["a".into(), "b".into()],
            ..Default::default()
        };
        w.active_tab_ids.insert("p".into(), "a".into());
        s.windows.insert("w".into(), w);
        s
    }

    fn card(tab_id: &str) -> StripHover {
        StripHover {
            window_id: "w".into(),
            tab_id: tab_id.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_card_shows_only_for_the_chip_still_pointed_at() {
        let (mut t, s) = (State::default(), browser());
        let old = strip_chip_entered(&mut t, &s, "w", "a").unwrap();
        let new = strip_chip_entered(&mut t, &s, "w", "b").unwrap();
        show_hover(&mut t, &s, old, card("a"));
        assert_eq!(t.hover, None);
        show_hover(&mut t, &s, new, card("b"));
        assert_eq!(t.hover, Some(card("b")));
        strip_chip_pressed(&mut t, "b");
        assert_eq!(t.hover, None);
        assert_eq!(strip_chip_entered(&mut t, &s, "w", "b"), None);
    }

    #[test]
    fn a_notice_clears_when_its_tab_shows() {
        let (mut t, mut s) = (State::default(), browser());
        note_background_tab(&mut t, &s, "w", "b", "a");
        let notice = shown_notice(&t, "w").cloned().unwrap();
        assert_eq!(hold_new_tab_notice(&t, "w", &notice, true), Some(true));
        clear_notices_of_gone_or_shown_tabs(&mut t, &s);
        assert!(shown_notice(&t, "w").is_some());
        s.windows
            .get_mut("w")
            .unwrap()
            .active_tab_ids
            .insert("p".into(), "b".into());
        clear_notices_of_gone_or_shown_tabs(&mut t, &s);
        assert!(shown_notice(&t, "w").is_none());
    }
}
