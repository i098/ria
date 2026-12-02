// Ported from ardia apps/browser/src/state/tabs/pageState.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The page state of each tab (status, prompts, new-tab view), its ready mark and its open popover.
//!
//! Changes from Ardia:
//! - The popover functions of `popoverDismiss.ts` (`togglePopover`, `dismissPopoverByPress`, `closeEveryPopover`)
//!   are here too.
//! - `usePages` is the `pages`, `ready` and `popover` fields of `tabs::State`, so these functions take that state.
//! - `startPopoverEscape` (focus capture and app events) stays with the platform slice that owns `captureEscape`.

use std::cell::{Cell, RefCell};

use super::{
    PagePopover, PageState, PatchPagePatch, SetPopoverPopover, State, StatePopoverValue, tabs::now,
};
use crate::kernel::Number;

const SAME_PRESS_MS: f64 = 600.0;

thread_local! {
    static PRESSED_AWAY: RefCell<Option<(String, StatePopoverValue, f64)>> = const { RefCell::new(None) };
    static READINESS: Cell<f64> = const { Cell::new(0.0) };
}

fn popover_value(p: PagePopover) -> StatePopoverValue {
    match p {
        PagePopover::Popups => StatePopoverValue::Popups,
        PagePopover::Zoom => StatePopoverValue::Zoom,
        PagePopover::SiteControls => StatePopoverValue::SiteControls,
        PagePopover::HiddenElements => StatePopoverValue::HiddenElements,
    }
}

/// The popover of a `setPopover` action.
pub fn set_popover_value(p: SetPopoverPopover) -> StatePopoverValue {
    match p {
        SetPopoverPopover::Popups => StatePopoverValue::Popups,
        SetPopoverPopover::Zoom => StatePopoverValue::Zoom,
        SetPopoverPopover::SiteControls => StatePopoverValue::SiteControls,
        SetPopoverPopover::HiddenElements => StatePopoverValue::HiddenElements,
    }
}

/// `patchPage`: lay the set fields of `patch` over the page (or the idle page), and write only on a change.
// shortcut: a patch field set to JSON `null` (for example `crashed: null`) reads as absent and changes nothing;
// upgrade the patch fields to `Option<Option<_>>` when the page-event slice needs to clear them.
pub fn patch_page(t: &mut State, tab_id: &str, patch: &PatchPagePatch) {
    let current = t.pages.get(tab_id).cloned().unwrap_or_default();
    let mut value = serde_json::to_value(&current).expect("a page is JSON");
    if let (Some(fields), serde_json::Value::Object(over)) = (
        value.as_object_mut(),
        serde_json::to_value(patch).expect("a patch is JSON"),
    ) {
        fields.extend(over);
    }
    let next: PageState = serde_json::from_value(value).unwrap_or_else(|_| current.clone());
    if next != current {
        t.pages.insert(tab_id.to_owned(), next);
    }
}

/// `pageOf`.
pub fn page_of(t: &State, tab_id: &str) -> PageState {
    t.pages.get(tab_id).cloned().unwrap_or_default()
}

/// `markTabReady`.
pub fn mark_tab_ready(t: &mut State, tab_id: &str) {
    let n = READINESS.get() + 1.0;
    READINESS.set(n);
    t.ready.insert(tab_id.to_owned(), Number(n));
}

/// `isTabReady`.
pub fn is_tab_ready(t: &State, tab_id: Option<&str>) -> bool {
    tab_id.is_some_and(|id| t.ready.get(id).is_some_and(|n| n.0 != 0.0))
}

/// `popoverOf`.
pub fn popover_of(t: &State, tab_id: &str) -> Option<StatePopoverValue> {
    t.popover.get(tab_id).copied().flatten()
}

/// `setPopover`.
pub fn set_popover(t: &mut State, tab_id: &str, popover: Option<StatePopoverValue>) {
    t.popover.insert(tab_id.to_owned(), popover);
}

// shortcut: Ardia's `dismissZoomPopover` also stops the zoom bubble's close timer and its `shown` mark, which live in
// the unported site slice; the popover itself closes here. Call `site::DismissZoomPopover` when that slice lands.
fn close_popover(t: &mut State, tab_id: &str) {
    set_popover(t, tab_id, None);
}

/// `dismissPopoverByPress`.
pub fn dismiss_popover_by_press(t: &mut State, tab_id: &str) {
    let Some(popover) = popover_of(t, tab_id) else {
        return;
    };
    PRESSED_AWAY.set(Some((tab_id.to_owned(), popover, now())));
    close_popover(t, tab_id);
}

/// `closedByThisPress`: whether the press that opens `popover` is the press that just closed it.
pub fn closed_by_this_press(tab_id: &str, popover: StatePopoverValue, now: f64) -> bool {
    let away = PRESSED_AWAY.take();
    away.is_some_and(|(id, p, at)| id == tab_id && p == popover && now - at < SAME_PRESS_MS)
}

/// `togglePopover`.
pub fn toggle_popover(t: &mut State, tab_id: &str, popover: PagePopover) {
    let popover = popover_value(popover);
    if closed_by_this_press(tab_id, popover, now()) {
        return;
    }
    let next = (popover_of(t, tab_id) != Some(popover)).then_some(popover);
    set_popover(t, tab_id, next);
}

/// `closeEveryPopover`.
pub fn close_every_popover(t: &mut State) {
    let open: Vec<String> = t
        .popover
        .iter()
        .filter(|(_, p)| p.is_some())
        .map(|(id, _)| id.clone())
        .collect();
    for id in open {
        close_popover(t, &id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_that_closed_a_popover_does_not_open_it_again() {
        let mut t = State::default();
        toggle_popover(&mut t, "a", PagePopover::Zoom);
        assert_eq!(popover_of(&t, "a"), Some(StatePopoverValue::Zoom));
        dismiss_popover_by_press(&mut t, "a");
        toggle_popover(&mut t, "a", PagePopover::Zoom);
        assert_eq!(popover_of(&t, "a"), None);
        toggle_popover(&mut t, "a", PagePopover::Zoom);
        toggle_popover(&mut t, "b", PagePopover::Popups);
        close_every_popover(&mut t);
        assert_eq!((popover_of(&t, "a"), popover_of(&t, "b")), (None, None));
    }

    #[test]
    fn patch_page_writes_only_set_fields() {
        let mut t = State::default();
        let status = PatchPagePatch {
            status: Some("Loading".into()),
            ..Default::default()
        };
        patch_page(&mut t, "a", &status);
        patch_page(
            &mut t,
            "a",
            &PatchPagePatch {
                fullscreen: Some(true),
                ..Default::default()
            },
        );
        let page = page_of(&t, "a");
        assert_eq!((page.status.as_str(), page.fullscreen), ("Loading", true));
        mark_tab_ready(&mut t, "a");
        assert!(is_tab_ready(&t, Some("a")) && !is_tab_ready(&t, Some("b")));
    }
}
