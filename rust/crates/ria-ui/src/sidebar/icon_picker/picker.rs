// Ported from ardia apps/browser/src/components/sidebar/IconPicker.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `IconPicker` and `PickerPanel` (`IconPicker.tsx:22-69`): the sidebar's Change Icon picker. It reads the target,
//! places the panel of `crate::icon_picker` beside the sidebar, and writes the chosen icon.
//!
//! Changes from Ardia:
//! - The open picker lives in the source of [`super::placeholder`] (`sidebarUi.iconPicker`), and the shell shows
//!   this view while `Route::SidebarIconPicker` is in the overlay layer.
//! - [`open_icon_picker`] is `openIconPicker` (`state/sidebar/actions.ts:110-113`) without the `hover: null` write:
//!   the hover card keeps its own state.
//! - Ardia passes callbacks as action props; here an action carries the icon it chooses.

use std::rc::Rc;

use ria_state::browser::SidebarSide;
use ria_state::sidebar::{Anchor, StateIconPickerKind};
use rune::{Cx, El, el};

use super::placeholder::{
    IconTarget, PLACEHOLDER_WINDOW, has_own_group_icon, no_row_icon, placeholder_symbols,
    with_source,
};
use crate::host::Host;
use crate::icon_picker::panel::{PickerProps, icon_picker_layer};
use crate::icon_picker::place::{Place, Room, clamp_left, clamp_top};
use crate::icon_picker::source::PickerAction;
use crate::icon_picker::tokens::{SIDEBAR_GAP, WIDTH, WINDOW_MARGIN};
use crate::route::Route;

/// The top that the panel aims at when the target has no anchor (`anchor?.y ?? 60`, `IconPicker.tsx:64`).
const NO_ANCHOR_TOP: f32 = 60.0;

/// `besideSidebar` (`IconPicker.tsx:30-37`): the left edge of a panel that opens beside the sidebar. On the left
/// side it starts a gap past the sidebar, or a gap past the anchor when the anchor ends sooner; on the right side
/// it ends a gap before the sidebar, or a gap before the anchor when the anchor starts later.
pub fn beside_sidebar(
    anchor: Option<&Anchor>,
    sidebar_width: f32,
    side: SidebarSide,
    room_width: f32,
) -> f32 {
    let anchor = anchor.map(|a| (a.x.0 as f32, a.width.0 as f32));
    match side {
        SidebarSide::Right => {
            let edge = room_width - sidebar_width - SIDEBAR_GAP;
            anchor.map_or(edge, |(x, _)| edge.max(x - SIDEBAR_GAP)) - WIDTH
        }
        SidebarSide::Left => {
            let edge = sidebar_width + SIDEBAR_GAP;
            anchor.map_or(edge, |(x, width)| edge.min(x + width + SIDEBAR_GAP))
        }
    }
}

/// `placeIn` (`IconPicker.tsx:63-66`): the top a window margin above the anchor, clamped into the room; the left
/// beside the sidebar, clamped into the room when there is an anchor.
pub fn place_in(
    anchor: Option<&Anchor>,
    sidebar_width: f32,
    side: SidebarSide,
    height: f32,
    room: Room,
) -> Place {
    let y = anchor.map_or(NO_ANCHOR_TOP, |a| a.y.0 as f32);
    let left = beside_sidebar(anchor, sidebar_width, side, room.width);
    Place {
        top: clamp_top(y - WINDOW_MARGIN, height, room),
        left: if anchor.is_some() {
            clamp_left(left, room)
        } else {
            left
        },
        upward: false,
    }
}

/// The current icon that the panel marks (`IconPicker.tsx:40-42`): a group without an icon of its own has none.
pub fn current_of(kind: StateIconPickerKind, stored: Option<String>) -> Option<String> {
    match kind {
        StateIconPickerKind::Group if !has_own_group_icon(stored.as_deref()) => None,
        _ => stored,
    }
}

/// The chips under the grid (`IconPicker.tsx:51-54`): "No Icon" for a pinned row, primary when the row shows only
/// its title; "Reset Icon" when the target has an icon.
pub fn actions_for(pinned_row: bool, current: Option<&str>) -> Vec<PickerAction> {
    let no_icon = no_row_icon();
    let mut actions = Vec::new();
    if pinned_row {
        actions.push(PickerAction {
            title: "No Icon".into(),
            icon: Some("textformat"),
            primary: current == Some(no_icon.as_str()),
            choose: Some(no_icon),
        });
    }
    if current.is_some() {
        actions.push(PickerAction {
            title: "Reset Icon".into(),
            icon: None,
            primary: false,
            choose: None,
        });
    }
    actions
}

/// `openIconPicker` (`state/sidebar/actions.ts:110-113`): measure the row, keep the target, show the picker. The
/// panel state empties, so a new target starts fresh (`key={picker.id}`, `IconPicker.tsx:25`).
pub fn open_icon_picker<S: Host>(s: &mut S, window: &str, kind: StateIconPickerKind, id: &str) {
    with_source(|source| {
        let anchor = source.anchor_of(window, id);
        source.set_picker(Some(IconTarget {
            kind,
            id: id.into(),
            window_id: window.into(),
            anchor,
        }));
    });
    let ui = s.ui_mut();
    ui.icon_picker = Default::default();
    ui.open(Route::SidebarIconPicker);
}

/// `close` (`IconPicker.tsx:44`): clear `sidebarUi.iconPicker` and the panel state; the picker leaves the overlay
/// layer.
pub fn close<S: Host>(s: &mut S) {
    with_source(|source| source.set_picker(None));
    let ui = s.ui_mut();
    ui.icon_picker = Default::default();
    ui.overlays
        .retain(|route| *route != Route::SidebarIconPicker);
}

/// `choose` (`IconPicker.tsx:45-48`): write the icon to the target, then close.
fn choose<S: Host>(s: &mut S, target: &IconTarget, icon: Option<String>) {
    with_source(|source| source.set_icon(target, icon));
    close(s);
}

/// `IconPicker` (`IconPicker.tsx:22-26`): the panel of the target of this window, keyed by the target id so that a
/// new target starts fresh; nothing when the picker is closed or belongs to another window.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let Some(picker) =
        with_source(|source| source.picker()).filter(|p| p.window_id == PLACEHOLDER_WINDOW)
    else {
        return el();
    };
    el().key(format!("sidebar-icon-picker:{}", picker.id))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(picker_panel(state, cx, picker))
}

/// `PickerPanel` (`IconPicker.tsx:39-69`).
fn picker_panel<S: Host>(state: &S, cx: &mut Cx<S>, picker: IconTarget) -> El {
    let (stored, row, side, sidebar_width) = with_source(|source| {
        (
            source.current_icon(&picker),
            source.is_pinned_row(&picker),
            source.sidebar_side(&picker.window_id),
            source.sidebar_width(&picker.window_id),
        )
    });
    let current = current_of(picker.kind, stored);
    let actions = actions_for(row, current.as_deref());
    let anchor = picker.anchor.clone();
    let target = Rc::new(picker);
    icon_picker_layer(
        state,
        cx,
        PickerProps {
            current,
            symbols: placeholder_symbols(),
            actions,
            on_choose: Rc::new(move |s: &mut S, icon| choose(s, &target, icon)),
            on_close: Rc::new(close::<S>),
            place_in: Rc::new(move |height, room| {
                place_in(anchor.as_ref(), sidebar_width, side, height, room)
            }),
        },
    )
}

#[cfg(test)]
mod tests {
    use ria_state::kernel::Number;

    use super::*;

    const ROOM: Room = Room {
        width: 1200.0,
        height: 800.0,
    };

    fn at(x: f64, y: f64, width: f64) -> Anchor {
        Anchor {
            x: Number(x),
            y: Number(y),
            width: Number(width),
            height: Number(36.0),
        }
    }

    #[test]
    fn a_left_sidebar_opens_the_panel_past_the_sidebar_or_the_anchor() {
        // No anchor: a gap past the sidebar.
        assert_eq!(
            beside_sidebar(None, 240.0, SidebarSide::Left, 1200.0),
            246.0
        );
        // The anchor ends before the sidebar: a gap past the anchor.
        assert_eq!(
            beside_sidebar(
                Some(&at(40.0, 0.0, 160.0)),
                240.0,
                SidebarSide::Left,
                1200.0
            ),
            206.0
        );
        // The anchor ends past the sidebar: capped at the sidebar.
        assert_eq!(
            beside_sidebar(
                Some(&at(40.0, 0.0, 240.0)),
                240.0,
                SidebarSide::Left,
                1200.0
            ),
            246.0
        );
    }

    #[test]
    fn a_right_sidebar_ends_the_panel_before_the_sidebar_or_the_anchor() {
        let edge = 1200.0 - 240.0 - SIDEBAR_GAP;
        assert_eq!(
            beside_sidebar(None, 240.0, SidebarSide::Right, 1200.0),
            edge - WIDTH
        );
        // The anchor starts past the sidebar edge: a gap before the anchor.
        assert_eq!(
            beside_sidebar(
                Some(&at(1000.0, 0.0, 180.0)),
                240.0,
                SidebarSide::Right,
                1200.0
            ),
            1000.0 - SIDEBAR_GAP - WIDTH
        );
        // The anchor starts before the sidebar edge: the sidebar edge.
        assert_eq!(
            beside_sidebar(
                Some(&at(900.0, 0.0, 280.0)),
                240.0,
                SidebarSide::Right,
                1200.0
            ),
            edge - WIDTH
        );
    }

    #[test]
    fn the_panel_clamps_into_the_room() {
        // The top sits a window margin above the anchor.
        let place = place_in(
            Some(&at(40.0, 220.0, 240.0)),
            240.0,
            SidebarSide::Left,
            300.0,
            ROOM,
        );
        assert_eq!((place.top, place.left), (220.0 - WINDOW_MARGIN, 246.0));
        // A low anchor pushes the panel up to the bottom margin; a high one down to the top margin.
        let low = place_in(
            Some(&at(40.0, 700.0, 240.0)),
            240.0,
            SidebarSide::Left,
            300.0,
            ROOM,
        );
        assert_eq!(low.top, 800.0 - WINDOW_MARGIN - 300.0);
        let high = place_in(
            Some(&at(40.0, 4.0, 240.0)),
            240.0,
            SidebarSide::Left,
            300.0,
            ROOM,
        );
        assert_eq!(high.top, WINDOW_MARGIN);
        // No anchor: the top aims at 60, and the left is not clamped.
        let free = place_in(None, 240.0, SidebarSide::Left, 300.0, ROOM);
        assert_eq!(free.top, NO_ANCHOR_TOP - WINDOW_MARGIN);
        // A narrow room clamps the left inside its side margin.
        let narrow = Room {
            width: 400.0,
            height: 800.0,
        };
        let squeezed = place_in(
            Some(&at(40.0, 220.0, 240.0)),
            240.0,
            SidebarSide::Left,
            300.0,
            narrow,
        );
        assert_eq!(squeezed.left, narrow.width - WINDOW_MARGIN - WIDTH);
    }

    #[test]
    fn the_actions_follow_the_row_and_the_icon() {
        let no_icon = no_row_icon();
        // A pinned row that shows only its title: "No Icon" is primary, and the icon can be reset.
        let pinned = actions_for(true, Some(&no_icon));
        assert_eq!(
            pinned
                .iter()
                .map(|a| (a.title.as_str(), a.primary))
                .collect::<Vec<_>>(),
            [("No Icon", true), ("Reset Icon", false)]
        );
        assert_eq!(pinned[0].choose.as_deref(), Some(no_icon.as_str()));
        assert_eq!(pinned[1].choose, None);
        // A tab without an icon has no action.
        assert!(actions_for(false, None).is_empty());
        // A group without an own icon reads as no icon.
        let group = current_of(
            StateIconPickerKind::Group,
            Some(super::super::placeholder::no_group_icon()),
        );
        assert_eq!(group, None);
    }
}
